use vortex_ir::{FieldSnapshot3D, SurfaceField3D, SurfaceSample3D};

/// Extracts fluid-solid boundary face samples, static pressure coefficient Cp,
/// and integrated aerodynamic force coefficients (cd, cl, cz) from a 3D snapshot.
pub fn extract_surface_3d(
    snap: &FieldSnapshot3D,
    lx: f64,
    ly: f64,
    lz: f64,
    u_inflow: f32,
    ref_area_phys: f32,
) -> SurfaceField3D {
    let nx = snap.nx as usize;
    let ny = snap.ny as usize;
    let nz = snap.nz as usize;
    let dx = (lx / (nx.max(1) as f64)) as f32;
    let dy = (ly / (ny.max(1) as f64)) as f32;
    let dz = (lz / (nz.max(1) as f64)) as f32;

    // Estimate reference static pressure p_inf from west inlet plane (x = 1)
    let mut p_sum = 0.0f64;
    let mut p_cnt = 0usize;
    let x_ref = 1.min(nx.saturating_sub(1));
    for z in 0..nz {
        for y in 0..ny {
            let idx = (z * ny + y) * nx + x_ref;
            if snap.solid[idx] == 0 {
                p_sum += snap.pressure[idx] as f64;
                p_cnt += 1;
            }
        }
    }
    let p_inf = if p_cnt > 0 {
        (p_sum / p_cnt as f64) as f32
    } else {
        0.0
    };
    let q_inf = (0.5 * u_inflow * u_inflow).max(1e-8);

    let dirs: [(i32, i32, i32, f32); 6] = [
        (1, 0, 0, dy * dz),
        (-1, 0, 0, dy * dz),
        (0, 1, 0, dx * dz),
        (0, -1, 0, dx * dz),
        (0, 0, 1, dx * dy),
        (0, 0, -1, dx * dy),
    ];

    let mut samples = Vec::new();
    let mut fx = 0.0f64;
    let mut fy = 0.0f64;
    let mut fz = 0.0f64;

    for z in 0..nz {
        for y in 0..ny {
            for x in 0..nx {
                let idx = (z * ny + y) * nx + x;
                if snap.solid[idx] == 0 {
                    continue;
                }
                for &(dx_i, dy_i, dz_i, face_area) in &dirs {
                    let tx = x as i32 + dx_i;
                    let ty = y as i32 + dy_i;
                    let tz = z as i32 + dz_i;
                    if tx < 0
                        || tx >= nx as i32
                        || ty < 0
                        || ty >= ny as i32
                        || tz < 0
                        || tz >= nz as i32
                    {
                        continue;
                    }
                    let nidx = ((tz as usize) * ny + (ty as usize)) * nx + (tx as usize);
                    if snap.solid[nidx] == 0 {
                        let p = snap.pressure[nidx];
                        let dp = p - p_inf;
                        let cp = dp / q_inf;
                        let nx_f = dx_i as f32;
                        let ny_f = dy_i as f32;
                        let nz_f = dz_i as f32;

                        // Force on solid from fluid pressure: F = -dp * n * A
                        fx -= (dp as f64) * (nx_f as f64) * (face_area as f64);
                        fy -= (dp as f64) * (ny_f as f64) * (face_area as f64);
                        fz -= (dp as f64) * (nz_f as f64) * (face_area as f64);

                        samples.push(SurfaceSample3D {
                            x: ((x as f32) + 0.5 + 0.5 * nx_f) * dx,
                            y: ((y as f32) + 0.5 + 0.5 * ny_f) * dy,
                            z: ((z as f32) + 0.5 + 0.5 * nz_f) * dz,
                            nx: nx_f,
                            ny: ny_f,
                            nz: nz_f,
                            area: face_area,
                            pressure: p,
                            cp,
                        });
                    }
                }
            }
        }
    }

    let denom = (q_inf as f64) * (ref_area_phys as f64).max(1e-8);
    SurfaceField3D {
        step: snap.step,
        p_inf,
        q_inf,
        cd: (fx / denom) as f32,
        cl: (fy / denom) as f32,
        cz: (fz / denom) as f32,
        samples,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn uniform_pressure_gives_zero_net_force_and_gradient_gives_archimedes_drag() {
        let (nx, ny, nz) = (16u32, 16u32, 16u32);
        let n = (nx * ny * nz) as usize;
        let mut solid = vec![0u8; n];
        for z in 4..12 {
            for y in 4..12 {
                for x in 4..12 {
                    solid[((z * ny + y) * nx + x) as usize] = 1;
                }
            }
        }

        // 1. Uniform pressure -> zero net force
        let snap_uniform = FieldSnapshot3D {
            nx,
            ny,
            nz,
            step: 1,
            u: vec![0.0; n],
            v: vec![0.0; n],
            w: vec![0.0; n],
            speed: vec![0.0; n],
            rho: vec![1.0; n],
            pressure: vec![0.05; n],
            solid: solid.clone(),
        };
        let surf_u = extract_surface_3d(&snap_uniform, 1.0, 1.0, 1.0, 0.1, 0.25);
        assert_eq!(surf_u.samples.len(), 6 * 8 * 8);
        assert!(surf_u.cd.abs() < 1e-6);
        assert!(surf_u.cl.abs() < 1e-6);
        assert!(surf_u.cz.abs() < 1e-6);

        // 2. Linear pressure p(x) = -x -> net force in +X > 0
        let mut p_grad = vec![0.0f32; n];
        for z in 0..nz {
            for y in 0..ny {
                for x in 0..nx {
                    let idx = ((z * ny + y) * nx + x) as usize;
                    p_grad[idx] = -((x as f32 + 0.5) / nx as f32);
                }
            }
        }
        let snap_grad = FieldSnapshot3D {
            pressure: p_grad,
            ..snap_uniform
        };
        let surf_g = extract_surface_3d(&snap_grad, 1.0, 1.0, 1.0, 0.1, 0.25);
        assert!(surf_g.cd > 0.0, "expected positive drag, got {}", surf_g.cd);
        assert!(surf_g.cl.abs() < 1e-5);
        assert!(surf_g.cz.abs() < 1e-5);
    }
}
