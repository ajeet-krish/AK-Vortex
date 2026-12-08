struct Params {
    nx: u32,
    ny: u32,
    mode: u32, // 0 = LidCavity, 1 = ChannelFlow
    u_inflow: f32,
    s_shear: f32,
    s_bulk: f32,
    s_normal: f32,
    _pad: f32,
};

@group(0) @binding(0) var<uniform> params: Params;
@group(0) @binding(1) var<storage, read> f_in: array<f32>;
@group(0) @binding(2) var<storage, read_write> f_out: array<f32>;
@group(0) @binding(3) var<storage, read> solid: array<u32>;
@group(0) @binding(4) var<storage, read_write> macro_out: array<vec4<f32>>;

fn cx_val(i: u32) -> i32 {
    switch i {
        case 1u, 5u, 8u: { return 1; }
        case 3u, 6u, 7u: { return -1; }
        default: { return 0; }
    }
}

fn cy_val(i: u32) -> i32 {
    switch i {
        case 2u, 5u, 6u: { return 1; }
        case 4u, 7u, 8u: { return -1; }
        default: { return 0; }
    }
}

fn opp_dir(i: u32) -> u32 {
    switch i {
        case 1u: { return 3u; }
        case 2u: { return 4u; }
        case 3u: { return 1u; }
        case 4u: { return 2u; }
        case 5u: { return 7u; }
        case 6u: { return 8u; }
        case 7u: { return 5u; }
        case 8u: { return 6u; }
        default: { return 0u; }
    }
}

fn weight_val(i: u32) -> f32 {
    if i == 0u {
        return 4.0 / 9.0;
    } else if i <= 4u {
        return 1.0 / 9.0;
    } else {
        return 1.0 / 36.0;
    }
}

@compute @workgroup_size(16, 16, 1)
fn main(@builtin(global_invocation_id) gid: vec3<u32>) {
    let x = gid.x;
    let y = gid.y;
    if x >= params.nx || y >= params.ny {
        return;
    }

    let idx = y * params.nx + x;
    let base = idx * 9u;

    if solid[idx] != 0u {
        macro_out[idx] = vec4<f32>(0.0, 0.0, 1.0, 0.0);
        for (var i = 0u; i < 9u; i = i + 1u) {
            f_out[base + i] = f_in[base + i];
        }
        return;
    }

    // Pull streaming with half-way bounce-back
    var pop: array<f32, 9>;
    for (var i = 0u; i < 9u; i = i + 1u) {
        let sx = i32(x) - cx_val(i);
        let sy = i32(y) - cy_val(i);
        if sx >= 0 && sx < i32(params.nx) && sy >= 0 && sy < i32(params.ny) {
            let sidx = u32(sy) * params.nx + u32(sx);
            if solid[sidx] != 0u {
                pop[i] = f_in[base + opp_dir(i)];
            } else {
                pop[i] = f_in[sidx * 9u + i];
            }
        } else {
            pop[i] = f_in[base + opp_dir(i)];
        }
    }

    // Boundary conditions before collision
    if params.mode == 0u {
        // LidCavity
        if y == params.ny - 1u && x > 0u && x < params.nx - 1u {
            let r = pop[0] + pop[1] + pop[3] + 2.0 * (pop[2] + pop[5] + pop[6]);
            pop[4] = pop[2];
            pop[7] = pop[5] + 0.5 * (pop[1] - pop[3]) - 0.5 * r * params.u_inflow;
            pop[8] = pop[6] - 0.5 * (pop[1] - pop[3]) + 0.5 * r * params.u_inflow;
        } else if x == 0u || x == params.nx - 1u || y == 0u {
            for (var i = 0u; i < 9u; i = i + 1u) {
                f_out[base + i] = weight_val(i);
            }
            macro_out[idx] = vec4<f32>(0.0, 0.0, 1.0, 0.0);
            return;
        }
    } else {
        // ChannelFlow
        if x == 0u && y > 0u && y < params.ny - 1u {
            let u_in = params.u_inflow;
            let r = (pop[0] + pop[2] + pop[4] + 2.0 * (pop[3] + pop[6] + pop[7])) / max(1.0 - u_in, 0.1);
            pop[1] = pop[3] + (2.0 / 3.0) * r * u_in;
            pop[5] = pop[7] - 0.5 * (pop[2] - pop[4]) + (1.0 / 6.0) * r * u_in;
            pop[8] = pop[6] + 0.5 * (pop[2] - pop[4]) + (1.0 / 6.0) * r * u_in;
        } else if y == 0u {
            pop[2] = pop[4];
            pop[5] = pop[8];
            pop[6] = pop[7];
        } else if y == params.ny - 1u {
            pop[4] = pop[2];
            pop[7] = pop[6];
            pop[8] = pop[5];
        }
    }

    var r = 0.0;
    var ux = 0.0;
    var uy = 0.0;
    for (var i = 0u; i < 9u; i = i + 1u) {
        r = r + pop[i];
        ux = ux + pop[i] * f32(cx_val(i));
        uy = uy + pop[i] * f32(cy_val(i));
    }
    let inv_r = select(1.0, 1.0 / r, r > 1e-6);
    ux = ux * inv_r;
    uy = uy * inv_r;
    let spd = sqrt(ux * ux + uy * uy);
    macro_out[idx] = vec4<f32>(ux, uy, r, spd);

    // MRT collision
    let sum_ax = pop[1] + pop[2] + pop[3] + pop[4];
    let sum_diag = pop[5] + pop[6] + pop[7] + pop[8];
    let uu = ux * ux + uy * uy;

    let m0 = pop[0] + sum_ax + sum_diag;
    let m1 = (-4.0 * pop[0] - sum_ax + 2.0 * sum_diag) - params.s_bulk * ((-4.0 * pop[0] - sum_ax + 2.0 * sum_diag) - r * (-2.0 + 3.0 * uu));
    let m2 = (4.0 * pop[0] - 2.0 * sum_ax + sum_diag) - params.s_bulk * ((4.0 * pop[0] - 2.0 * sum_ax + sum_diag) - r * (1.0 - 3.0 * uu));
    let m3 = pop[1] - pop[3] + pop[5] - pop[6] - pop[7] + pop[8];
    let m4 = (-2.0 * (pop[1] - pop[3]) + pop[5] - pop[6] - pop[7] + pop[8]) - params.s_normal * ((-2.0 * (pop[1] - pop[3]) + pop[5] - pop[6] - pop[7] + pop[8]) + r * ux);
    let m5 = pop[2] - pop[4] + pop[5] + pop[6] - pop[7] - pop[8];
    let m6 = (-2.0 * (pop[2] - pop[4]) + pop[5] + pop[6] - pop[7] - pop[8]) - params.s_normal * ((-2.0 * (pop[2] - pop[4]) + pop[5] + pop[6] - pop[7] - pop[8]) + r * uy);
    let m7 = ((pop[1] + pop[3]) - (pop[2] + pop[4])) - params.s_shear * (((pop[1] + pop[3]) - (pop[2] + pop[4])) - r * (ux * ux - uy * uy));
    let m8 = (pop[5] - pop[6] + pop[7] - pop[8]) - params.s_shear * ((pop[5] - pop[6] + pop[7] - pop[8]) - r * ux * uy);

    f_out[base + 0u] = (m0 - m1 + m2) / 9.0;
    f_out[base + 1u] = (4.0 * m0 - m1 - 2.0 * m2 + 6.0 * m3 - 6.0 * m4 + 9.0 * m7) / 36.0;
    f_out[base + 2u] = (4.0 * m0 - m1 - 2.0 * m2 + 6.0 * m5 - 6.0 * m6 - 9.0 * m7) / 36.0;
    f_out[base + 3u] = (4.0 * m0 - m1 - 2.0 * m2 - 6.0 * m3 + 6.0 * m4 + 9.0 * m7) / 36.0;
    f_out[base + 4u] = (4.0 * m0 - m1 - 2.0 * m2 - 6.0 * m5 + 6.0 * m6 - 9.0 * m7) / 36.0;
    f_out[base + 5u] = (4.0 * m0 + 2.0 * m1 + m2 + 6.0 * m3 + 3.0 * m4 + 6.0 * m5 + 3.0 * m6 + 9.0 * m8) / 36.0;
    f_out[base + 6u] = (4.0 * m0 + 2.0 * m1 + m2 - 6.0 * m3 - 3.0 * m4 + 6.0 * m5 + 3.0 * m6 - 9.0 * m8) / 36.0;
    f_out[base + 7u] = (4.0 * m0 + 2.0 * m1 + m2 - 6.0 * m3 - 3.0 * m4 - 6.0 * m5 - 3.0 * m6 + 9.0 * m8) / 36.0;
    f_out[base + 8u] = (4.0 * m0 + 2.0 * m1 + m2 + 6.0 * m3 + 3.0 * m4 - 6.0 * m5 - 3.0 * m6 - 9.0 * m8) / 36.0;
}
