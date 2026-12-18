struct Params3D {
    nx: u32,
    ny: u32,
    nz: u32,
    mode: u32,            // 0 = LidCavity, 1 = ExternalFlow
    u_inflow: f32,
    tau: f32,
    use_les: u32,         // 0 = off, 1 = on
    cs_smagorinsky: f32,
    free_slip_sides: u32, // 0 = no-slip, 1 = free-slip
    internal_flow: u32,   // 1 = velocity inlet with free pressure, pressure outlet
    omega_max: f32,
    trt: u32,             // 1 = two-relaxation-time collision
};

@group(0) @binding(0) var<uniform> params: Params3D;
@group(0) @binding(1) var<storage, read> f_in: array<f32>;
@group(0) @binding(2) var<storage, read_write> f_out: array<f32>;
@group(0) @binding(3) var<storage, read> solid: array<u32>;
@group(0) @binding(4) var<storage, read_write> macro_out: array<vec4<f32>>;
@group(0) @binding(5) var<storage, read> bouzidi_q: array<f32>;

fn cx3(i: u32) -> i32 {
    switch i {
        case 1u, 7u, 9u, 11u, 13u: { return 1; }
        case 2u, 8u, 10u, 12u, 14u: { return -1; }
        default: { return 0; }
    }
}

fn cy3(i: u32) -> i32 {
    switch i {
        case 3u, 7u, 10u, 15u, 17u: { return 1; }
        case 4u, 8u, 9u, 16u, 18u: { return -1; }
        default: { return 0; }
    }
}

fn cz3(i: u32) -> i32 {
    switch i {
        case 5u, 11u, 14u, 15u, 18u: { return 1; }
        case 6u, 12u, 13u, 16u, 17u: { return -1; }
        default: { return 0; }
    }
}

fn opp3(i: u32) -> u32 {
    switch i {
        case 1u: { return 2u; }
        case 2u: { return 1u; }
        case 3u: { return 4u; }
        case 4u: { return 3u; }
        case 5u: { return 6u; }
        case 6u: { return 5u; }
        case 7u: { return 8u; }
        case 8u: { return 7u; }
        case 9u: { return 10u; }
        case 10u: { return 9u; }
        case 11u: { return 12u; }
        case 12u: { return 11u; }
        case 13u: { return 14u; }
        case 14u: { return 13u; }
        case 15u: { return 16u; }
        case 16u: { return 15u; }
        case 17u: { return 18u; }
        case 18u: { return 17u; }
        default: { return 0u; }
    }
}

fn reflect_y3(i: u32) -> u32 {
    switch i {
        case 3u: { return 4u; }
        case 4u: { return 3u; }
        case 7u: { return 9u; }
        case 8u: { return 10u; }
        case 9u: { return 7u; }
        case 10u: { return 8u; }
        case 15u: { return 18u; }
        case 16u: { return 17u; }
        case 17u: { return 16u; }
        case 18u: { return 15u; }
        default: { return i; }
    }
}

fn reflect_z3(i: u32) -> u32 {
    switch i {
        case 5u: { return 6u; }
        case 6u: { return 5u; }
        case 11u: { return 13u; }
        case 12u: { return 14u; }
        case 13u: { return 11u; }
        case 14u: { return 12u; }
        case 15u: { return 17u; }
        case 16u: { return 18u; }
        case 17u: { return 15u; }
        case 18u: { return 16u; }
        default: { return i; }
    }
}

fn weight3(i: u32) -> f32 {
    if i == 0u {
        return 1.0 / 3.0;
    } else if i <= 6u {
        return 1.0 / 18.0;
    } else {
        return 1.0 / 36.0;
    }
}

fn feq3(i: u32, rho: f32, ux: f32, uy: f32, uz: f32) -> f32 {
    let cx = f32(cx3(i));
    let cy = f32(cy3(i));
    let cz = f32(cz3(i));
    let cu = cx * ux + cy * uy + cz * uz;
    let uu = ux * ux + uy * uy + uz * uz;
    return weight3(i) * rho * (1.0 + 3.0 * cu + 4.5 * cu * cu - 1.5 * uu);
}

@compute @workgroup_size(4, 4, 4)
fn main(@builtin(global_invocation_id) gid: vec3<u32>) {
    let x = gid.x;
    let y = gid.y;
    let z = gid.z;
    if x >= params.nx || y >= params.ny || z >= params.nz {
        return;
    }

    let n_cells = params.nx * params.ny * params.nz;
    let idx = (z * params.ny + y) * params.nx + x;

    if solid[idx] != 0u {
        macro_out[idx] = vec4<f32>(0.0, 0.0, 0.0, 1.0);
        for (var i = 0u; i < 19u; i = i + 1u) {
            f_out[i * n_cells + idx] = f_in[i * n_cells + idx];
        }
        return;
    }

    var pop: array<f32, 19>;
    for (var i = 0u; i < 19u; i = i + 1u) {
        let sx = i32(x) - cx3(i);
        let sy = i32(y) - cy3(i);
        let sz = i32(z) - cz3(i);

        if params.mode == 0u {
            if sy >= i32(params.ny) {
                pop[i] = f_in[opp3(i) * n_cells + idx]
                    + 6.0 * weight3(i) * f32(cx3(i)) * params.u_inflow;
            } else if sx < 0 || sx >= i32(params.nx) || sy < 0 || sz < 0 || sz >= i32(params.nz) {
                pop[i] = f_in[opp3(i) * n_cells + idx];
            } else {
                let sidx = (u32(sz) * params.ny + u32(sy)) * params.nx + u32(sx);
                if solid[sidx] != 0u {
                    let q = bouzidi_q[i * n_cells + idx];
                    if q > 0.0 {
                        let fx = i32(x) + cx3(i);
                        let fy = i32(y) + cy3(i);
                        let fz = i32(z) + cz3(i);
                        if fx >= 0 && fx < i32(params.nx) && fy >= 0 && fy < i32(params.ny) && fz >= 0 && fz < i32(params.nz) {
                            let fidx = (u32(fz) * params.ny + u32(fy)) * params.nx + u32(fx);
                            if solid[fidx] == 0u {
                                if q < 0.5 {
                                    pop[i] = max(0.0, 2.0 * q * f_in[opp3(i) * n_cells + idx] + (1.0 - 2.0 * q) * f_in[opp3(i) * n_cells + fidx]);
                                } else {
                                    pop[i] = max(0.0, (0.5 / q) * f_in[opp3(i) * n_cells + idx] + ((2.0 * q - 1.0) / (2.0 * q)) * f_in[i * n_cells + idx]);
                                }
                            } else {
                                pop[i] = f_in[opp3(i) * n_cells + idx];
                            }
                        } else {
                            pop[i] = f_in[opp3(i) * n_cells + idx];
                        }
                    } else {
                        pop[i] = f_in[opp3(i) * n_cells + idx];
                    }
                } else {
                    pop[i] = f_in[i * n_cells + sidx];
                }
            }
        } else {
            if sx < 0 {
                if params.internal_flow != 0u {
                    let nb = (z * params.ny + y) * params.nx + 1u;
                    var rc = 0.0;
                    var ux_n = 0.0;
                    var uy_n = 0.0;
                    var uz_n = 0.0;
                    for (var k = 0u; k < 19u; k = k + 1u) {
                        let fk = f_in[k * n_cells + nb];
                        rc = rc + fk;
                        ux_n = ux_n + fk * f32(cx3(k));
                        uy_n = uy_n + fk * f32(cy3(k));
                        uz_n = uz_n + fk * f32(cz3(k));
                    }
                    let inv_c = select(1.0, 1.0 / rc, rc > 1e-6);
                    ux_n = ux_n * inv_c; uy_n = uy_n * inv_c; uz_n = uz_n * inv_c;
                    let fneq_nb = f_in[i * n_cells + nb] - feq3(i, rc, ux_n, uy_n, uz_n);
                    pop[i] = feq3(i, rc, params.u_inflow, 0.0, 0.0) + fneq_nb;
                } else {
                    pop[i] = feq3(i, 1.0, params.u_inflow, 0.0, 0.0);
                }
            } else if sx >= i32(params.nx) {
                if params.internal_flow != 0u {
                    let nb = (z * params.ny + y) * params.nx + (params.nx - 2u);
                    var rc = 0.0;
                    var ux_c = 0.0;
                    var uy_c = 0.0;
                    var uz_c = 0.0;
                    for (var k = 0u; k < 19u; k = k + 1u) {
                        let fk = f_in[k * n_cells + nb];
                        rc = rc + fk;
                        ux_c = ux_c + fk * f32(cx3(k));
                        uy_c = uy_c + fk * f32(cy3(k));
                        uz_c = uz_c + fk * f32(cz3(k));
                    }
                    let inv_c = select(1.0, 1.0 / rc, rc > 1e-6);
                    ux_c = ux_c * inv_c; uy_c = uy_c * inv_c; uz_c = uz_c * inv_c;
                    let fneq_nb = f_in[i * n_cells + nb] - feq3(i, rc, ux_c, uy_c, uz_c);
                    pop[i] = feq3(i, 1.0, ux_c, uy_c, uz_c) + fneq_nb;
                } else {
                    let ex_idx = (z * params.ny + y) * params.nx + (params.nx - 2u);
                    pop[i] = f_in[i * n_cells + ex_idx];
                }
            } else if sy < 0 || sy >= i32(params.ny) {
                if params.free_slip_sides == 3u {
                    if sy < 0 {
                        pop[i] = f_in[reflect_y3(i) * n_cells + idx];
                    } else {
                        pop[i] = f_in[opp3(i) * n_cells + idx];
                    }
                } else if params.free_slip_sides == 2u {
                    if sy < 0 {
                        pop[i] = f_in[reflect_y3(i) * n_cells + idx];
                    } else {
                        pop[i] = feq3(i, 1.0, params.u_inflow, 0.0, 0.0);
                    }
                } else if params.free_slip_sides != 0u {
                    pop[i] = f_in[reflect_y3(i) * n_cells + idx];
                } else {
                    pop[i] = f_in[opp3(i) * n_cells + idx];
                }
            } else if sz < 0 || sz >= i32(params.nz) {
                if params.free_slip_sides == 3u {
                    if sz < 0 {
                        pop[i] = f_in[reflect_z3(i) * n_cells + idx];
                    } else {
                        pop[i] = f_in[opp3(i) * n_cells + idx];
                    }
                } else if params.free_slip_sides == 2u {
                    pop[i] = feq3(i, 1.0, params.u_inflow, 0.0, 0.0);
                } else if params.free_slip_sides != 0u {
                    pop[i] = f_in[reflect_z3(i) * n_cells + idx];
                } else {
                    pop[i] = f_in[opp3(i) * n_cells + idx];
                }
            } else {
                let sidx = (u32(sz) * params.ny + u32(sy)) * params.nx + u32(sx);
                if solid[sidx] != 0u {
                    let q = bouzidi_q[i * n_cells + idx];
                    if q > 0.0 {
                        let fx = i32(x) + cx3(i);
                        let fy = i32(y) + cy3(i);
                        let fz = i32(z) + cz3(i);
                        if fx >= 0 && fx < i32(params.nx) && fy >= 0 && fy < i32(params.ny) && fz >= 0 && fz < i32(params.nz) {
                            let fidx = (u32(fz) * params.ny + u32(fy)) * params.nx + u32(fx);
                            if solid[fidx] == 0u {
                                if q < 0.5 {
                                    pop[i] = max(0.0, 2.0 * q * f_in[opp3(i) * n_cells + idx] + (1.0 - 2.0 * q) * f_in[opp3(i) * n_cells + fidx]);
                                } else {
                                    pop[i] = max(0.0, (0.5 / q) * f_in[opp3(i) * n_cells + idx] + ((2.0 * q - 1.0) / (2.0 * q)) * f_in[i * n_cells + idx]);
                                }
                            } else {
                                pop[i] = f_in[opp3(i) * n_cells + idx];
                            }
                        } else {
                            pop[i] = f_in[opp3(i) * n_cells + idx];
                        }
                    } else {
                        pop[i] = f_in[opp3(i) * n_cells + idx];
                    }
                } else {
                    pop[i] = f_in[i * n_cells + sidx];
                }
            }
        }
    }

    var r = 0.0;
    var ux = 0.0;
    var uy = 0.0;
    var uz = 0.0;
    for (var i = 0u; i < 19u; i = i + 1u) {
        r = r + pop[i];
        ux = ux + pop[i] * f32(cx3(i));
        uy = uy + pop[i] * f32(cy3(i));
        uz = uz + pop[i] * f32(cz3(i));
    }
    let inv_r = select(1.0, 1.0 / r, r > 1e-6);
    ux = ux * inv_r;
    uy = uy * inv_r;
    uz = uz * inv_r;
    macro_out[idx] = vec4<f32>(ux, uy, uz, r);

    var pxx = 0.0;
    var pyy = 0.0;
    var pzz = 0.0;
    var pxy = 0.0;
    var pxz = 0.0;
    var pyz = 0.0;
    var eq_arr: array<f32, 19>;

    for (var i = 0u; i < 19u; i = i + 1u) {
        let fe = feq3(i, r, ux, uy, uz);
        eq_arr[i] = fe;
        let fneq = pop[i] - fe;
        let cx = f32(cx3(i));
        let cy = f32(cy3(i));
        let cz = f32(cz3(i));
        pxx = pxx + fneq * cx * cx;
        pyy = pyy + fneq * cy * cy;
        pzz = pzz + fneq * cz * cz;
        pxy = pxy + fneq * cx * cy;
        pxz = pxz + fneq * cx * cz;
        pyz = pyz + fneq * cy * cz;
    }

    var tau_eff = params.tau;
    if params.use_les != 0u {
        let pi_norm = sqrt(
            pxx * pxx + pyy * pyy + pzz * pzz + 2.0 * (pxy * pxy + pxz * pxz + pyz * pyz)
        );
        let cs = params.cs_smagorinsky;
        tau_eff = 0.5 * (
            params.tau + sqrt(
                params.tau * params.tau
                    + 18.0 * 1.41421356 * cs * cs * pi_norm / max(r, 1e-6)
            )
        );
    }
    let omega = clamp(1.0 / tau_eff, 0.05, params.omega_max);
    let one_minus_omega = 1.0 - omega;

    if params.trt != 0u {
        let omega_minus = 8.0 * (2.0 - omega) / (8.0 - omega);
        let one_minus_minus = 1.0 - omega_minus;
        for (var i = 0u; i < 19u; i = i + 1u) {
            let io = opp3(i);
            let feo = feq3(io, r, ux, uy, uz);
            let fplus = 0.5 * (pop[i] + pop[io]);
            let fminus = 0.5 * (pop[i] - pop[io]);
            let feplus = 0.5 * (eq_arr[i] + feo);
            let feminus = 0.5 * (eq_arr[i] - feo);
            f_out[i * n_cells + idx] = eq_arr[i]
                + one_minus_omega * (fplus - feplus)
                + one_minus_minus * (fminus - feminus);
        }
    } else {
        for (var i = 0u; i < 19u; i = i + 1u) {
            let cx = f32(cx3(i));
            let cy = f32(cy3(i));
            let cz = f32(cz3(i));
            let f1 = 4.5 * weight3(i) * (
                (cx * cx - 1.0 / 3.0) * pxx
                    + (cy * cy - 1.0 / 3.0) * pyy
                    + (cz * cz - 1.0 / 3.0) * pzz
                    + 2.0 * cx * cy * pxy
                    + 2.0 * cx * cz * pxz
                    + 2.0 * cy * cz * pyz
            );
            f_out[i * n_cells + idx] = eq_arr[i] + one_minus_omega * f1;
        }
    }
}
