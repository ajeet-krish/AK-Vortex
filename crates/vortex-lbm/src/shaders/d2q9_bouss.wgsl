struct Params2D {
    nx: u32,
    ny: u32,
    axisymmetric: u32,
    open_boundaries: u32,
    forced: u32,
    wall_fixed: u32,
    _pad0: u32,
    _pad1: u32,
    tau: f32,
    tau_t: f32,
    theta_wall: f32,
    theta_inlet: f32,
    buoyancy_y: f32,
    u_inflow: f32,
    _pad2: f32,
    _pad3: f32,
};

@group(0) @binding(0) var<uniform> p: Params2D;
@group(0) @binding(1) var<storage, read> f_in: array<f32>;
@group(0) @binding(2) var<storage, read_write> f_out: array<f32>;
@group(0) @binding(3) var<storage, read> g_in: array<f32>;
@group(0) @binding(4) var<storage, read_write> g_out: array<f32>;
@group(0) @binding(5) var<storage, read> solid: array<u32>;
@group(0) @binding(6) var<storage, read_write> macro_out: array<vec4<f32>>;

fn cx(i: u32) -> i32 {
    switch i {
        case 1u: { return 1; }
        case 3u: { return -1; }
        case 5u: { return 1; }
        case 6u: { return -1; }
        case 7u: { return -1; }
        case 8u: { return 1; }
        default: { return 0; }
    }
}
fn cy(i: u32) -> i32 {
    switch i {
        case 2u: { return 1; }
        case 4u: { return -1; }
        case 5u: { return 1; }
        case 6u: { return 1; }
        case 7u: { return -1; }
        case 8u: { return -1; }
        default: { return 0; }
    }
}
fn opp(i: u32) -> u32 {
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
fn w9(i: u32) -> f32 {
    if i == 0u { return 4.0 / 9.0; }
    if i <= 4u { return 1.0 / 9.0; }
    return 1.0 / 36.0;
}
fn mirror_x(i: u32) -> u32 {
    switch i {
        case 1u: { return 3u; }
        case 3u: { return 1u; }
        case 5u: { return 6u; }
        case 6u: { return 5u; }
        case 7u: { return 8u; }
        case 8u: { return 7u; }
        default: { return i; }
    }
}
fn feq(i: u32, rho: f32, ux: f32, uy: f32) -> f32 {
    let cxx = f32(cx(i));
    let cyy = f32(cy(i));
    let cu = cxx * ux + cyy * uy;
    let uu = ux * ux + uy * uy;
    return w9(i) * rho * (1.0 + 3.0 * cu + 4.5 * cu * cu - 1.5 * uu);
}

// D2Q5 scalar directions: 0 rest, 1 +x, 2 +y, 3 -x, 4 -y
fn gcx(i: u32) -> i32 {
    if i == 1u { return 1; }
    if i == 3u { return -1; }
    return 0;
}
fn gcy(i: u32) -> i32 {
    if i == 2u { return 1; }
    if i == 4u { return -1; }
    return 0;
}
fn gopp(i: u32) -> u32 {
    switch i {
        case 1u: { return 3u; }
        case 2u: { return 4u; }
        case 3u: { return 1u; }
        case 4u: { return 2u; }
        default: { return 0u; }
    }
}
fn gw(i: u32) -> f32 {
    if i == 0u { return 1.0 / 3.0; }
    return 1.0 / 6.0;
}
fn gmirror_x(i: u32) -> u32 {
    if i == 1u { return 3u; }
    if i == 3u { return 1u; }
    return i;
}
fn geq(i: u32, theta: f32, ux: f32, uy: f32) -> f32 {
    let cxx = f32(gcx(i));
    let cyy = f32(gcy(i));
    return gw(i) * theta * (1.0 + 3.0 * (cxx * ux + cyy * uy));
}

@compute @workgroup_size(16, 16, 1)
fn main(@builtin(global_invocation_id) gid: vec3<u32>) {
    let x = gid.x;
    let y = gid.y;
    if x >= p.nx || y >= p.ny {
        return;
    }
    let nx = p.nx;
    let ny = p.ny;
    let idx = y * nx + x;
    let fb = idx * 9u;
    let gb = idx * 5u;

    if solid[idx] != 0u {
        for (var i = 0u; i < 9u; i = i + 1u) {
            f_out[fb + i] = f_in[fb + i];
        }
        for (var i = 0u; i < 5u; i = i + 1u) {
            g_out[gb + i] = g_in[gb + i];
        }
        macro_out[idx] = vec4<f32>(0.0, 0.0, 1.0, p.theta_wall);
        return;
    }

    var pop: array<f32, 9>;
    for (var i = 0u; i < 9u; i = i + 1u) {
        let sx = i32(x) - cx(i);
        let sy = i32(y) - cy(i);
        let oi = opp(i);
        if sx >= 0 && sx < i32(nx) && sy >= 0 && sy < i32(ny) {
            let sidx = u32(sy) * nx + u32(sx);
            if solid[sidx] != 0u {
                pop[i] = f_in[fb + oi];
            } else {
                pop[i] = f_in[sidx * 9u + i];
            }
        } else if p.axisymmetric != 0u && x == 0u && cx(i) > 0 {
            pop[i] = f_in[fb + mirror_x(i)];
        } else if p.forced != 0u && x == 0u && cx(i) > 0 {
            pop[i] = feq(i, 1.0, p.u_inflow, 0.0);
        } else if p.forced != 0u && x == nx - 1u && cx(i) < 0 {
            let ex = (y * nx + (nx - 2u)) * 9u;
            pop[i] = f_in[ex + i];
        } else if p.open_boundaries != 0u {
            pop[i] = w9(i);
        } else {
            pop[i] = f_in[fb + oi];
        }
    }

    var r = 0.0;
    var ux = 0.0;
    var uy = 0.0;
    for (var i = 0u; i < 9u; i = i + 1u) {
        r = r + pop[i];
        ux = ux + pop[i] * f32(cx(i));
        uy = uy + pop[i] * f32(cy(i));
    }
    let inv_r = select(1.0, 1.0 / r, r > 1e-6);
    ux = ux * inv_r;
    uy = uy * inv_r;

    var gpop: array<f32, 5>;
    for (var i = 0u; i < 5u; i = i + 1u) {
        let sx = i32(x) - gcx(i);
        let sy = i32(y) - gcy(i);
        let oi = gopp(i);
        if sx >= 0 && sx < i32(nx) && sy >= 0 && sy < i32(ny) {
            let sidx = u32(sy) * nx + u32(sx);
            if solid[sidx] != 0u {
                if p.wall_fixed != 0u {
                    gpop[i] = -g_in[gb + oi] + 2.0 * gw(i) * p.theta_wall;
                } else {
                    gpop[i] = g_in[gb + oi];
                }
            } else {
                gpop[i] = g_in[sidx * 5u + i];
            }
        } else if p.axisymmetric != 0u && x == 0u && gcx(i) > 0 {
            gpop[i] = g_in[gb + gmirror_x(i)];
        } else if p.forced != 0u && x == 0u && gcx(i) > 0 {
            gpop[i] = geq(i, p.theta_inlet, p.u_inflow, 0.0);
        } else if p.forced != 0u && x == nx - 1u && gcx(i) < 0 {
            let ex = (y * nx + (nx - 2u)) * 5u;
            gpop[i] = g_in[ex + i];
        } else if p.open_boundaries != 0u {
            gpop[i] = gw(i) * p.theta_inlet;
        } else {
            gpop[i] = g_in[gb + oi];
        }
    }
    var th = 0.0;
    for (var i = 0u; i < 5u; i = i + 1u) {
        th = th + gpop[i];
    }

    let r_lat = f32(x) + 0.5;
    var src_mass = 0.0;
    var fx = 0.0;
    var fy = r * p.buoyancy_y * th;
    var src_t = 0.0;
    if p.axisymmetric != 0u && r_lat > 0.25 {
        src_mass = -r * ux / r_lat;
        fx = fx - r * ux * ux / r_lat;
        fy = fy - r * ux * uy / r_lat;
        src_t = -th * ux / r_lat;
    }

    let omega = 1.0 / p.tau;
    let omega_t = 1.0 / p.tau_t;
    let uu = ux * ux + uy * uy;
    for (var i = 0u; i < 9u; i = i + 1u) {
        let cxx = f32(cx(i));
        let cyy = f32(cy(i));
        let cu = cxx * ux + cyy * uy;
        let fe = w9(i) * r * (1.0 + 3.0 * cu + 4.5 * cu * cu - 1.5 * uu);
        let force = 3.0 * w9(i) * (cxx * fx + cyy * fy);
        f_out[fb + i] = fe + (1.0 - omega) * (pop[i] - fe) + force + w9(i) * src_mass;
    }
    for (var i = 0u; i < 5u; i = i + 1u) {
        let cxx = f32(gcx(i));
        let cyy = f32(gcy(i));
        let ge = gw(i) * th * (1.0 + 3.0 * (cxx * ux + cyy * uy));
        g_out[gb + i] = ge + (1.0 - omega_t) * (gpop[i] - ge) + gw(i) * src_t;
    }
    macro_out[idx] = vec4<f32>(ux, uy, r, th);
}
