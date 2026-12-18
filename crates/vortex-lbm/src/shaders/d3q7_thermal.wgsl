struct ThermalParams3D {
    nx: u32,
    ny: u32,
    nz: u32,
    wall_fixed: u32,
    forced_inlet: u32,
    _pad0: u32,
    _pad1: u32,
    _pad2: u32,
    tau_t: f32,
    u_inflow: f32,
    theta_wall: f32,
    theta_inlet: f32,
};

@group(0) @binding(0) var<uniform> p: ThermalParams3D;
@group(0) @binding(1) var<storage, read> macro_in: array<vec4<f32>>;
@group(0) @binding(2) var<storage, read> g_in: array<f32>;
@group(0) @binding(3) var<storage, read_write> g_out: array<f32>;
@group(0) @binding(4) var<storage, read> solid: array<u32>;
@group(0) @binding(5) var<storage, read_write> theta_out: array<f32>;

fn cx(i: u32) -> i32 {
    if i == 1u { return 1; }
    if i == 2u { return -1; }
    return 0;
}
fn cy(i: u32) -> i32 {
    if i == 3u { return 1; }
    if i == 4u { return -1; }
    return 0;
}
fn cz(i: u32) -> i32 {
    if i == 5u { return 1; }
    if i == 6u { return -1; }
    return 0;
}
fn opp(i: u32) -> u32 {
    switch i {
        case 1u: { return 2u; }
        case 2u: { return 1u; }
        case 3u: { return 4u; }
        case 4u: { return 3u; }
        case 5u: { return 6u; }
        case 6u: { return 5u; }
        default: { return 0u; }
    }
}
fn w7(i: u32) -> f32 {
    if i == 0u { return 0.25; }
    return 0.125;
}
fn geq7(i: u32, theta: f32, ux: f32, uy: f32, uz: f32) -> f32 {
    let cu = f32(cx(i)) * ux + f32(cy(i)) * uy + f32(cz(i)) * uz;
    return w7(i) * theta * (1.0 + 4.0 * cu);
}

@compute @workgroup_size(4, 4, 4)
fn main(@builtin(global_invocation_id) gid: vec3<u32>) {
    let x = gid.x;
    let y = gid.y;
    let z = gid.z;
    if x >= p.nx || y >= p.ny || z >= p.nz {
        return;
    }
    let nx = p.nx;
    let ny = p.ny;
    let nz = p.nz;
    let n_cells = nx * ny * nz;
    let idx = (z * ny + y) * nx + x;

    if solid[idx] != 0u {
        for (var i = 0u; i < 7u; i = i + 1u) {
            g_out[i * n_cells + idx] = g_in[i * n_cells + idx];
        }
        theta_out[idx] = p.theta_wall;
        return;
    }

    let mac = macro_in[idx];
    let ux = mac.x;
    let uy = mac.y;
    let uz = mac.z;

    var gpop: array<f32, 7>;
    for (var i = 0u; i < 7u; i = i + 1u) {
        let sx = i32(x) - cx(i);
        let sy = i32(y) - cy(i);
        let sz = i32(z) - cz(i);
        let oi = opp(i);
        if sx >= 0 && sx < i32(nx) && sy >= 0 && sy < i32(ny) && sz >= 0 && sz < i32(nz) {
            let sidx = (u32(sz) * ny + u32(sy)) * nx + u32(sx);
            if solid[sidx] != 0u {
                if p.wall_fixed != 0u {
                    gpop[i] = -g_in[oi * n_cells + idx] + 2.0 * w7(i) * p.theta_wall;
                } else {
                    gpop[i] = g_in[oi * n_cells + idx];
                }
            } else {
                gpop[i] = g_in[i * n_cells + sidx];
            }
        } else if x == 0u && cx(i) > 0 {
            gpop[i] = geq7(i, p.theta_inlet, p.u_inflow, 0.0, 0.0);
        } else if x == nx - 1u && cx(i) < 0 {
            let ex = (z * ny + y) * nx + (nx - 2u);
            gpop[i] = g_in[i * n_cells + ex];
        } else {
            if p._pad0 != 0u && (sy >= i32(ny) || sz < 0 || sz >= i32(nz)) {
                gpop[i] = geq7(i, p.theta_inlet, p.u_inflow, 0.0, 0.0);
            } else {
                // symmetry plane at y = 0 (adiabatic) or closed wall
                gpop[i] = g_in[oi * n_cells + idx];
            }
        }
    }
    var th = 0.0;
    for (var i = 0u; i < 7u; i = i + 1u) {
        th = th + gpop[i];
    }
    let omega_t = 1.0 / p.tau_t;
    for (var i = 0u; i < 7u; i = i + 1u) {
        let ge = geq7(i, th, ux, uy, uz);
        g_out[i * n_cells + idx] = ge + (1.0 - omega_t) * (gpop[i] - ge);
    }
    theta_out[idx] = th;
}
