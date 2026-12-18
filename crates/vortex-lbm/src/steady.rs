//! Steady incompressible Navier-Stokes finite-volume solver on the voxel fluid
//! grid (SIMPLE with collocated Rhie-Chow fluxes). Used for the cold-plate
//! steady hydraulic convergence study.

use rayon::prelude::*;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;
use vortex_ir::{parse_stl_bytes, Point3};

use crate::voxelizer::voxelize_stl_triangles;

#[derive(Debug, Clone, Deserialize)]
pub struct SteadyGrid {
    pub nx: u32,
    pub ny: u32,
    pub nz: u32,
    pub lx: f64,
    pub ly: f64,
    pub lz: f64,
}

#[derive(Debug, Clone, Deserialize)]
pub struct SteadyConfig {
    pub id: String,
    pub grid: SteadyGrid,
    pub stl_path: String,
    pub scale: f64,
    pub offset: [f64; 3],
    pub mass_flow_kg_s: f64,
    pub rho: f64,
    pub mu: f64,
    pub out_dir: String,
    #[serde(default)]
    pub alpha_u: Option<f64>,
    #[serde(default)]
    pub alpha_p: Option<f64>,
    #[serde(default)]
    pub max_outer: Option<usize>,
    #[serde(default)]
    pub tol: Option<f64>,
    #[serde(default)]
    pub init_plane: bool,
    #[serde(default)]
    pub init_from: Option<String>,
    #[serde(default)]
    pub simplec: bool,
    #[serde(default)]
    pub avg_last: Option<usize>,
}

struct MatrixLite {
    na: usize,
    diag: Vec<f64>,
    rhs: Vec<f64>,
    nb: Vec<i32>,
    coef: Vec<f64>,
}

fn line_gs_apply(m: &MatrixLite, columns: &[Vec<i32>], r: &[f64], out: &mut [f64]) {
    let na = m.na;
    let mut cprime: Vec<f64> = Vec::with_capacity(64);
    let mut dprime: Vec<f64> = Vec::with_capacity(64);
    let mut seg: Vec<usize> = Vec::with_capacity(64);
    for col in columns.iter() {
        let mut k = 0usize;
        while k < col.len() {
            seg.clear();
            let first = col[k] as usize;
            seg.push(first);
            k += 1;
            while k < col.len() {
                let prev = *seg.last().unwrap();
                let next = col[k] as usize;
                if m.nb[4 * na + prev] == next as i32 {
                    seg.push(next);
                    k += 1;
                } else {
                    break;
                }
            }
            let ns = seg.len();
            cprime.clear();
            dprime.clear();
            for (idx, &i) in seg.iter().enumerate() {
                let mut sum = r[i];
                for &d in &[1usize, 3] {
                    let j = m.nb[d * na + i];
                    if j >= 0 {
                        sum -= m.coef[d * na + i] * out[j as usize];
                    }
                }
                let a = if idx > 0 { m.coef[5 * na + i] } else { 0.0 };
                let b = m.diag[i];
                let c = if idx + 1 < ns {
                    m.coef[4 * na + i]
                } else {
                    0.0
                };
                if idx == 0 {
                    let denom = b.max(1e-30);
                    cprime.push(c / denom);
                    dprime.push(sum / denom);
                } else {
                    let denom = (b - a * cprime[idx - 1]).max(1e-30);
                    cprime.push(c / denom);
                    dprime.push((sum - a * dprime[idx - 1]) / denom);
                }
            }
            for idx in (0..ns).rev() {
                let val = if idx + 1 < ns {
                    dprime[idx] - cprime[idx] * out[seg[idx + 1]]
                } else {
                    dprime[idx]
                };
                out[seg[idx]] = val;
            }
        }
    }
    let y: Vec<f64> = out.to_vec();
    for col in columns.iter().rev() {
        let mut k = 0usize;
        while k < col.len() {
            seg.clear();
            let first = col[k] as usize;
            seg.push(first);
            k += 1;
            while k < col.len() {
                let prev = *seg.last().unwrap();
                let next = col[k] as usize;
                if m.nb[4 * na + prev] == next as i32 {
                    seg.push(next);
                    k += 1;
                } else {
                    break;
                }
            }
            let ns = seg.len();
            cprime.clear();
            dprime.clear();
            for (idx, &i) in seg.iter().enumerate() {
                let mut sum = y[i];
                for &d in &[0usize, 2] {
                    let j = m.nb[d * na + i];
                    if j >= 0 {
                        sum -= m.coef[d * na + i] * out[j as usize];
                    }
                }
                let a = if idx > 0 { m.coef[5 * na + i] } else { 0.0 };
                let b = m.diag[i];
                let c = if idx + 1 < ns {
                    m.coef[4 * na + i]
                } else {
                    0.0
                };
                if idx == 0 {
                    let denom = b.max(1e-30);
                    cprime.push(c / denom);
                    dprime.push(sum / denom);
                } else {
                    let denom = (b - a * cprime[idx - 1]).max(1e-30);
                    cprime.push(c / denom);
                    dprime.push((sum - a * dprime[idx - 1]) / denom);
                }
            }
            for idx in (0..ns).rev() {
                let val = if idx + 1 < ns {
                    dprime[idx] - cprime[idx] * out[seg[idx + 1]]
                } else {
                    dprime[idx]
                };
                out[seg[idx]] = val;
            }
        }
    }
}

fn matvec(m: &MatrixLite, x: &[f64], y: &mut [f64]) {
    let na = m.na;
    y.par_iter_mut().enumerate().for_each(|(i, yi)| {
        let mut s = m.diag[i] * x[i];
        for d in 0..6 {
            let j = m.nb[d * na + i];
            if j >= 0 {
                s += m.coef[d * na + i] * x[j as usize];
            }
        }
        *yi = s;
    });
}

fn norm2(a: &[f64]) -> f64 {
    a.par_iter().map(|&x| x * x).sum::<f64>().sqrt()
}
fn dot(a: &[f64], b: &[f64]) -> f64 {
    a.par_iter().zip(b.par_iter()).map(|(&x, &y)| x * y).sum()
}

fn gmres_solve(
    m: &MatrixLite,
    columns: &[Vec<i32>],
    x: &mut [f64],
    tol: f64,
    restart: usize,
    max_iter: usize,
) -> (usize, f64) {
    let na = m.na;
    let mut ax = vec![0.0f64; na];
    matvec(m, x, &mut ax);
    let mut r: Vec<f64> = (0..na).map(|i| m.rhs[i] - ax[i]).collect();
    let bnorm = norm2(&m.rhs).max(1e-30);
    let mut beta = norm2(&r);
    if beta / bnorm < tol {
        return (0, beta / bnorm);
    }
    let mdim = restart;
    let mut v: Vec<Vec<f64>> = Vec::with_capacity(mdim + 1);
    let mut h = vec![vec![0.0f64; mdim]; mdim + 1];
    let mut cs = vec![0.0f64; mdim];
    let mut sn = vec![0.0f64; mdim];
    let mut g = vec![0.0f64; mdim + 1];
    let mut total_iters = 0usize;
    let mut z = vec![0.0f64; na];
    let mut w = vec![0.0f64; na];
    let mut xwork = vec![0.0f64; na];

    'restart: loop {
        let v0: Vec<f64> = r.iter().map(|&val| val / beta).collect();
        v.clear();
        v.push(v0);
        for j in 0..=mdim {
            g[j] = 0.0;
        }
        g[0] = beta;
        let mut k_used = 0usize;
        for j in 0..mdim {
            total_iters += 1;
            line_gs_apply(m, columns, &v[j], &mut z);
            matvec(m, &z, &mut w);
            for i in 0..=j {
                let hij = dot(&w, &v[i]);
                h[i][j] = hij;
                for t in 0..na {
                    w[t] -= hij * v[i][t];
                }
            }
            let hnext = norm2(&w);
            h[j + 1][j] = hnext;
            if hnext > 1e-30 {
                let inv = 1.0 / hnext;
                let vj1: Vec<f64> = w.iter().map(|&val| val * inv).collect();
                v.push(vj1);
            } else {
                v.push(vec![0.0f64; na]);
            }
            for i in 0..j {
                let tmp = cs[i] * h[i][j] + sn[i] * h[i + 1][j];
                h[i + 1][j] = -sn[i] * h[i][j] + cs[i] * h[i + 1][j];
                h[i][j] = tmp;
            }
            let denom = (h[j][j] * h[j][j] + h[j + 1][j] * h[j + 1][j])
                .sqrt()
                .max(1e-30);
            let c = h[j][j] / denom;
            let s_sn = h[j + 1][j] / denom;
            cs[j] = c;
            sn[j] = s_sn;
            h[j][j] = denom;
            h[j + 1][j] = 0.0;
            let gj = g[j];
            g[j] = c * gj;
            g[j + 1] = -s_sn * gj;
            k_used = j + 1;
            let rel = g[j + 1].abs() / bnorm;
            if rel < tol || total_iters >= max_iter {
                break;
            }
        }
        let mut y = vec![0.0f64; k_used];
        for ii in (0..k_used).rev() {
            let mut sum = g[ii];
            for jj in (ii + 1)..k_used {
                sum -= h[ii][jj] * y[jj];
            }
            y[ii] = sum / h[ii][ii].max(1e-30);
        }
        for t in 0..na {
            xwork[t] = 0.0;
        }
        for i in 0..k_used {
            let yi = y[i];
            for t in 0..na {
                xwork[t] += yi * v[i][t];
            }
        }
        line_gs_apply(m, columns, &xwork, &mut z);
        for t in 0..na {
            x[t] += z[t];
        }
        matvec(m, x, &mut ax);
        for t in 0..na {
            r[t] = m.rhs[t] - ax[t];
        }
        beta = norm2(&r);
        let rel = beta / bnorm;
        if rel < tol || total_iters >= max_iter {
            return (total_iters, rel);
        }
    }
}

fn ssor_apply(m: &MatrixLite, r: &[f64], out: &mut [f64]) {
    let na = m.na;
    let omega = 1.6f64;
    for i in 0..na {
        let mut s = r[i];
        for &d in &[1usize, 3, 5] {
            let j = m.nb[d * na + i];
            if j >= 0 { s -= m.coef[d * na + i] * out[j as usize]; }
        }
        out[i] = s * omega / m.diag[i].max(1e-30);
    }
    for i in (0..na).rev() {
        let yi = out[i] * m.diag[i] / omega;
        let mut s = yi;
        for &d in &[0usize, 2, 4] {
            let j = m.nb[d * na + i];
            if j >= 0 { s -= m.coef[d * na + i] * out[j as usize]; }
        }
        out[i] = s * omega / m.diag[i].max(1e-30);
    }
}

fn pcg_ssor(m: &MatrixLite, x: &mut [f64], tol: f64, max_iter: usize) -> (usize, f64) {
    let na = m.na;
    let mut ax = vec![0.0f64; na];
    matvec(m, x, &mut ax);
    let mut r: Vec<f64> = (0..na).map(|i| m.rhs[i] - ax[i]).collect();
    let bnorm = norm2(&m.rhs).max(1e-30);
    let mut z = vec![0.0f64; na];
    ssor_apply(m, &r, &mut z);
    let mut p = z.clone();
    let mut ap = vec![0.0f64; na];
    let mut rz = dot(&r, &z);
    for it in 1..=max_iter {
        matvec(m, &p, &mut ap);
        let pap = dot(&p, &ap);
        if pap <= 1e-300 { break; }
        let alpha = rz / pap;
        for i in 0..na { x[i] += alpha * p[i]; r[i] -= alpha * ap[i]; }
        let rn = norm2(&r) / bnorm;
        
        if rn < tol { return (it, rn); }
        ssor_apply(m, &r, &mut z);
        let rz_new = dot(&r, &z);
        let beta = rz_new / rz.max(1e-300);
        for i in 0..na { p[i] = z[i] + beta * p[i]; }
        rz = rz_new;
    }
    (max_iter, norm2(&r) / bnorm)
}

fn gs_solve(
    x: &mut [f64],
    diag: &[f64],
    coef: &[f64],
    nb: &[i32],
    rhs: &[f64],
    na: usize,
    sweeps: usize,
) {
    for _ in 0..sweeps {
        for i in 0..na {
            let mut sum = rhs[i];
            for d in 0..6 {
                let j = nb[d * na + i];
                if j >= 0 {
                    sum -= coef[d * na + i] * x[j as usize];
                }
            }
            x[i] = sum / diag[i].max(1e-30);
        }
        for i in (0..na).rev() {
            let mut sum = rhs[i];
            for d in 0..6 {
                let j = nb[d * na + i];
                if j >= 0 {
                    sum -= coef[d * na + i] * x[j as usize];
                }
            }
            x[i] = sum / diag[i].max(1e-30);
        }
    }
}

pub fn run_steady(config_path: &str) -> Result<(), String> {
    let txt =
        fs::read_to_string(config_path).map_err(|e| format!("cannot read {config_path}: {e}"))?;
    let cfg: SteadyConfig = serde_json::from_str(&txt).map_err(|e| format!("bad config: {e}"))?;
    let nx = cfg.grid.nx as usize;
    let ny = cfg.grid.ny as usize;
    let nz = cfg.grid.nz as usize;
    let n = nx * ny * nz;
    let dx = cfg.grid.lx / nx as f64;
    let dy = cfg.grid.ly / ny as f64;
    let dz = cfg.grid.lz / nz as f64;
    let ax = dy * dz;
    let ay = dx * dz;
    let az = dx * dy;
    let vol = dx * dy * dz;
    let rho = cfg.rho;
    let mu = cfg.mu;
    let mdot = cfg.mass_flow_kg_s;
    let alpha_u = cfg.alpha_u.unwrap_or(0.6);
    let alpha_p = cfg.alpha_p.unwrap_or(0.25);
    let max_outer = cfg.max_outer.unwrap_or(1500);
    let tol = cfg.tol.unwrap_or(1e-5);

    // Voxelize fluid STL
    let bytes = fs::read(&cfg.stl_path).map_err(|e| format!("cannot read STL: {e}"))?;
    let geom = parse_stl_bytes(&cfg.stl_path, &bytes)?;
    let tris: Vec<[Point3; 3]> = geom
        .triangles
        .iter()
        .map(|tri| {
            tri.map(|p| {
                Point3::new(
                    p.x * cfg.scale + cfg.offset[0],
                    p.y * cfg.scale + cfg.offset[1],
                    p.z * cfg.scale + cfg.offset[2],
                )
            })
        })
        .collect();
    let mut stl_mask = vec![0u8; n];
    voxelize_stl_triangles(
        &tris,
        nx as u32,
        ny as u32,
        nz as u32,
        cfg.grid.lx,
        cfg.grid.ly,
        cfg.grid.lz,
        &mut stl_mask,
    );
    // fluid = interior of fluid STL (mask==1), unlike LBM solid mask
    let mut idg = vec![-1i32; n];
    let mut gidx: Vec<i32> = Vec::new();
    for i in 0..n {
        if stl_mask[i] != 0 {
            idg[i] = gidx.len() as i32;
            gidx.push(i as i32);
        }
    }
    let na = gidx.len();
    eprintln!("[steady] {} fluid cells={}", cfg.id, na);

    // Neighbors and boundary face types: 0 interior, 1 wall, 2 inlet, 3 outlet
    let mut nb = vec![-1i32; 6 * na];
    let mut ftype = vec![0u8; 6 * na];
    let mut n_inlet = 0usize;
    let mut n_outlet = 0usize;
    let offs = [
        1isize,
        -1,
        nx as isize,
        -(nx as isize),
        (nx * ny) as isize,
        -((nx * ny) as isize),
    ];
    for (aid, &gi) in gidx.iter().enumerate() {
        let i = gi as usize;
        let ix = i % nx;
        let iy = (i / nx) % ny;
        let iz = i / (nx * ny);
        for d in 0..6 {
            let (ok, ni) = match d {
                0 => (ix + 1 < nx, i + 1),
                1 => (ix > 0, i - 1),
                2 => (iy + 1 < ny, i + nx),
                3 => (iy > 0, i - nx),
                4 => (iz + 1 < nz, i + nx * ny),
                _ => (iz > 0, i - nx * ny),
            };
            if ok && stl_mask[ni] != 0 {
                nb[d * na + aid] = idg[ni];
                ftype[d * na + aid] = 0;
            } else {
                if d == 1 && ix == 0 {
                    ftype[d * na + aid] = 2;
                    n_inlet += 1;
                } else if d == 0 && ix == nx - 1 {
                    ftype[d * na + aid] = 3;
                    n_outlet += 1;
                } else {
                    ftype[d * na + aid] = 1;
                }
            }
        }
    }
    if n_inlet == 0 || n_outlet == 0 {
        return Err("missing inlet/outlet".to_string());
    }
    let fin_cell = mdot / n_inlet as f64;
    let u_in_avg = mdot / (rho * n_inlet as f64 * ax);
    let v_in = n_inlet as f64 * ax;
    let _ = offs;

    // Columns for line preconditioner
    let mut columns: Vec<Vec<i32>> = vec![Vec::new(); nx * ny];
    for (aid, &gi) in gidx.iter().enumerate() {
        let i = gi as usize;
        let ix = i % nx;
        let iy = (i / nx) % ny;
        columns[iy * nx + ix].push(aid as i32);
    }

    let mut u = vec![0.0f64; na];
    let mut v = vec![0.0f64; na];
    let mut w = vec![0.0f64; na];
    let mut p = vec![0.0f64; na];
    if cfg.init_plane {
        // Plane-averaged initial axial velocity so each x-plane carries the target flow
        let q_vol = mdot / rho;
        let mut counts = vec![0usize; nx];
        for &gi in &gidx {
            let ix = (gi as usize) % nx;
            counts[ix] += 1;
        }
        for (aid, &gi) in gidx.iter().enumerate() {
            let ix = (gi as usize) % nx;
            u[aid] = q_vol / ((counts[ix].max(1) as f64) * ax);
        }
    }
    if let Some(init_path) = &cfg.init_from {
        let bytes = fs::read(init_path).map_err(|e| format!("cannot read init snapshot: {e}"))?;
        if bytes.len() < 24 || &bytes[0..4] != b"V3D1" {
            return Err("bad init snapshot header".to_string());
        }
        let inx = u32::from_le_bytes(bytes[4..8].try_into().unwrap()) as usize;
        let iny = u32::from_le_bytes(bytes[8..12].try_into().unwrap()) as usize;
        let inz = u32::from_le_bytes(bytes[12..16].try_into().unwrap()) as usize;
        if inx != nx || iny != ny || inz != nz {
            return Err("init snapshot grid mismatch".to_string());
        }
        let n = nx * ny * nz;
        let mut off = 24usize;
        let names = ["u", "v", "w", "speed", "rho", "pressure"];
        let mut arrays: Vec<Vec<f32>> = Vec::with_capacity(6);
        for _ in 0..6 {
            let mut a = vec![0.0f32; n];
            for i in 0..n {
                a[i] = f32::from_le_bytes(bytes[off + 4 * i..off + 4 * i + 4].try_into().unwrap());
            }
            arrays.push(a);
            off += 4 * n;
        }
        for (aid, &gi) in gidx.iter().enumerate() {
            let i = gi as usize;
            u[aid] = arrays[0][i] as f64;
            v[aid] = arrays[1][i] as f64;
            w[aid] = arrays[2][i] as f64;
            p[aid] = arrays[5][i] as f64 * rho;
        }
        eprintln!("[steady] initialized from {} (u range {:.3}..{:.3}, p range {:.1}..{:.1} Pa)",
            init_path, u.iter().cloned().fold(f64::INFINITY, f64::min), u.iter().cloned().fold(f64::NEG_INFINITY, f64::max),
            p.iter().cloned().fold(f64::INFINITY, f64::min), p.iter().cloned().fold(f64::NEG_INFINITY, f64::max));
        let _ = names;
    }
    let mut fx = vec![0.0f64; na];
    let mut fy = vec![0.0f64; na];
    let mut fz = vec![0.0f64; na];
    if cfg.init_from.is_some() {
        for aid in 0..na {
            if let j = nb[aid] { if j >= 0 {
                fx[aid] = rho * ax * 0.5 * (u[aid] + u[j as usize]);
            }}
            if let j = nb[2 * na + aid] { if j >= 0 {
                fy[aid] = rho * ay * 0.5 * (v[aid] + v[j as usize]);
            }}
            if let j = nb[4 * na + aid] { if j >= 0 {
                fz[aid] = rho * az * 0.5 * (w[aid] + w[j as usize]);
            }}
        }
    }
    let mut fout = vec![0.0f64; na];
    let mut gx = vec![0.0f64; na];
    let mut gy = vec![0.0f64; na];
    let mut gz = vec![0.0f64; na];
    let mut a_p = vec![0.0f64; na];
    let mut coef = vec![0.0f64; 6 * na];
    let mut diag = vec![0.0f64; na];
    let mut rhs_x = vec![0.0f64; na];
    let mut rhs_y = vec![0.0f64; na];
    let mut rhs_z = vec![0.0f64; na];
    let mut dV = vec![0.0f64; na];
    let mut div = vec![0.0f64; na];
    let mut p_corr = vec![0.0f64; na];
    let mut p_nb = vec![-1i32; 6 * na];
    let mut p_coef = vec![0.0f64; 6 * na];
    let mut g_out = vec![0.0f64; na];
    let mut u_old = vec![0.0f64; na];
    let mut v_old = vec![0.0f64; na];
    let mut w_old = vec![0.0f64; na];

    let mut converged = false;
    let mut out_iter = 0usize;
    let mut last_rel_change = 1.0f64;
    let mut last_mass_res = 1.0f64;
    let mut last_p_iters = 0usize;

    let avg_last = cfg.avg_last.unwrap_or(0);
    let avg_start = if avg_last > 0 && max_outer > avg_last { max_outer - avg_last } else { usize::MAX };
    let mut avg_count = 0usize;
    let mut u_avg = vec![0.0f64; na];
    let mut v_avg = vec![0.0f64; na];
    let mut w_avg = vec![0.0f64; na];
    let mut p_avg = vec![0.0f64; na];
    let mut avg_out_flux = 0.0f64;

    for outer in 0..max_outer {
        out_iter = outer + 1;
        // Cell pressure face gradients
        for aid in 0..na {
            let mut p_e = 0.0;
            let mut p_w = 0.0;
            let mut p_n = 0.0;
            let mut p_s = 0.0;
            let mut p_u = 0.0;
            let mut p_d = 0.0;
            let nbe = nb[aid];
            if nbe >= 0 {
                p_e = 0.5 * (p[aid] + p[nbe as usize]);
            } else if ftype[aid] == 3 {
                p_e = 0.0;
            } else {
                p_e = p[aid];
            }
            let nbw = nb[na + aid];
            if nbw >= 0 {
                p_w = 0.5 * (p[aid] + p[nbw as usize]);
            } else {
                p_w = p[aid];
            }
            let nbn = nb[2 * na + aid];
            if nbn >= 0 {
                p_n = 0.5 * (p[aid] + p[nbn as usize]);
            } else {
                p_n = p[aid];
            }
            let nbs = nb[3 * na + aid];
            if nbs >= 0 {
                p_s = 0.5 * (p[aid] + p[nbs as usize]);
            } else {
                p_s = p[aid];
            }
            let nbu = nb[4 * na + aid];
            if nbu >= 0 {
                p_u = 0.5 * (p[aid] + p[nbu as usize]);
            } else {
                p_u = p[aid];
            }
            let nbd = nb[5 * na + aid];
            if nbd >= 0 {
                p_d = 0.5 * (p[aid] + p[nbd as usize]);
            } else {
                p_d = p[aid];
            }
            gx[aid] = (p_e - p_w) / dx;
            gy[aid] = (p_n - p_s) / dy;
            gz[aid] = (p_u - p_d) / dz;
            rhs_x[aid] = -ax * (p_e - p_w);
            rhs_y[aid] = -ay * (p_n - p_s);
            rhs_z[aid] = -az * (p_u - p_d);
        }

        // Momentum coefficients common to all components
        coef.fill(0.0);
        for aid in 0..na {
            let mut ap = 0.0;
            // interior faces
            for d in 0..6 {
                let j = nb[d * na + aid];
                if j >= 0 {
                    let area = if d < 2 {
                        ax
                    } else if d < 4 {
                        ay
                    } else {
                        az
                    };
                    let dist = if d < 2 {
                        dx
                    } else if d < 4 {
                        dy
                    } else {
                        dz
                    };
                    let f = match d {
                        0 => fx[aid],
                        1 => -fx[j as usize],
                        2 => fy[aid],
                        3 => -fy[j as usize],
                        4 => fz[aid],
                        _ => -fz[j as usize],
                    };
                    let dd = mu * area / dist;
                    ap += dd + f.max(0.0);
                    coef[d * na + aid] = -(dd + (-f).max(0.0));
                } else {
                    let ft = ftype[d * na + aid];
                    let area = if d < 2 {
                        ax
                    } else if d < 4 {
                        ay
                    } else {
                        az
                    };
                    let dist = if d < 2 {
                        dx
                    } else if d < 4 {
                        dy
                    } else {
                        dz
                    };
                    if ft == 1 || ft == 2 {
                        ap += 2.0 * mu * area / dist;
                    } else if ft == 3 {
                        ap += fout[aid].max(0.0);
                    }
                }
            }
            // inlet boundary constant contribution to x RHS
            let nbw = nb[na + aid];
            if nbw < 0 && ftype[na + aid] == 2 {
                let dd = 2.0 * mu * ax / dx;
                rhs_x[aid] += (dd + fin_cell) * u_in_avg;
            }
            a_p[aid] = ap;
            diag[aid] = ap / alpha_u;
            dV[aid] = if cfg.simplec {
                let mut sum_coef = 0.0f64;
                for d in 0..6 { sum_coef += coef[d * na + aid]; }
                let a_eff = (diag[aid] + sum_coef).max(0.05 * diag[aid]);
                vol / a_eff
            } else {
                vol / diag[aid]
            };
        }

        // Under-relaxation and momentum solve
        let relax = (1.0 - alpha_u) / alpha_u;
        u_old.copy_from_slice(&u);
        v_old.copy_from_slice(&v);
        w_old.copy_from_slice(&w);
        let mut rx = vec![0.0f64; na];
        let mut ry = vec![0.0f64; na];
        let mut rz = vec![0.0f64; na];
        for i in 0..na {
            rx[i] = rhs_x[i] + relax * a_p[i] * u_old[i];
            ry[i] = rhs_y[i] + relax * a_p[i] * v_old[i];
            rz[i] = rhs_z[i] + relax * a_p[i] * w_old[i];
        }
        gs_solve(&mut u, &diag, &coef, &nb, &rx, na, 6);
        gs_solve(&mut v, &diag, &coef, &nb, &ry, na, 6);
        gs_solve(&mut w, &diag, &coef, &nb, &rz, na, 6);
        if outer % 25 == 0 {
            let (mut mr, mut mr_i) = (0.0f64, 0usize);
            let mut scale = 1e-30f64;
            for i in 0..na {
                let mut lhs = diag[i] * u[i] - rx[i];
                for d in 0..6 { let j = nb[d * na + i]; if j >= 0 { lhs += coef[d * na + i] * u[j as usize]; } }
                if lhs.abs() > mr { mr = lhs.abs(); mr_i = i; }
                scale = scale.max((diag[i] * u[i]).abs());
            }
            eprintln!("[steady]   DIAG outer {} max_lin_res={:.3e} rel={:.3e} at ix={} iy={} iz={} u={:.3} scale={:.2e}",
                outer, mr, mr / scale, (gidx[mr_i] as usize) % nx, ((gidx[mr_i] as usize) / nx) % ny, (gidx[mr_i] as usize)/(nx*ny), u[mr_i], scale);
        }
        if outer < 3 {
            let mut max_res = 0.0f64;
            let mut max_rhs = 1e-30f64;
            for i in 0..na {
                let mut lhs = diag[i] * u[i] - rx[i];
                for d in 0..6 {
                    let j = nb[d * na + i];
                    if j >= 0 { lhs += coef[d * na + i] * u[j as usize]; }
                }
                max_res = max_res.max(lhs.abs());
                max_rhs = max_rhs.max(rx[i].abs());
            }
            eprintln!("[steady]   momentum x GS residual max={:.3e} rel={:.3e}", max_res, max_res / max_rhs);
        }

        // Rhie-Chow face mass fluxes
        for aid in 0..na {
            let j = nb[aid];
            if j >= 0 {
                let jj = j as usize;
                let dVf = 0.5 * (dV[aid] + dV[jj]);
                let uf = 0.5 * (u[aid] + u[jj]) + 0.5 * (dV[aid] * gx[aid] + dV[jj] * gx[jj])
                    - dVf * (p[jj] - p[aid]) / dx;
                fx[aid] = rho * ax * uf;
            }
            let j = nb[2 * na + aid];
            if j >= 0 {
                let jj = j as usize;
                let dVf = 0.5 * (dV[aid] + dV[jj]);
                let vf = 0.5 * (v[aid] + v[jj]) + 0.5 * (dV[aid] * gy[aid] + dV[jj] * gy[jj])
                    - dVf * (p[jj] - p[aid]) / dy;
                fy[aid] = rho * ay * vf;
            }
            let j = nb[4 * na + aid];
            if j >= 0 {
                let jj = j as usize;
                let dVf = 0.5 * (dV[aid] + dV[jj]);
                let wf = 0.5 * (w[aid] + w[jj]) + 0.5 * (dV[aid] * gz[aid] + dV[jj] * gz[jj])
                    - dVf * (p[jj] - p[aid]) / dz;
                fz[aid] = rho * az * wf;
            }
            if ftype[aid] == 3 {
                let u_out = u[aid] + dV[aid] * gx[aid] - dV[aid] * (0.0 - p[aid]) / (0.5 * dx);
                fout[aid] = rho * ax * u_out;
            }
        }

        // Divergence of face fluxes
        div.fill(0.0);
        for aid in 0..na {
            let mut dv = 0.0;
            let j = nb[aid];
            if j >= 0 {
                dv += fx[aid];
            } else if ftype[aid] == 3 {
                dv += fout[aid];
            }
            let j = nb[na + aid];
            if j >= 0 {
                dv -= fx[j as usize];
            } else if ftype[na + aid] == 2 {
                dv -= fin_cell;
            }
            let j = nb[2 * na + aid];
            if j >= 0 {
                dv += fy[aid];
            }
            let j = nb[3 * na + aid];
            if j >= 0 {
                dv -= fy[j as usize];
            }
            let j = nb[4 * na + aid];
            if j >= 0 {
                dv += fz[aid];
            }
            let j = nb[5 * na + aid];
            if j >= 0 {
                dv -= fz[j as usize];
            }
            div[aid] = dv;
        }

        // Pressure correction matrix
        let mut p_diag = vec![0.0f64; na];
        p_coef.fill(0.0);
        p_nb.fill(-1);
        g_out.fill(0.0);
        for aid in 0..na {
            // +x
            let j = nb[aid];
            if j >= 0 {
                let jj = j as usize;
                let dVf = 0.5 * (dV[aid] + dV[jj]);
                let g = rho * ax * dVf / dx;
                p_diag[aid] += g;
                p_coef[aid] = -g;
                p_nb[aid] = j;
                p_diag[jj] += g;
                p_coef[na + jj] = -g;
                p_nb[na + jj] = aid as i32;
            } else if ftype[aid] == 3 {
                let g = rho * ax * dV[aid] / (0.5 * dx);
                p_diag[aid] += g;
                g_out[aid] = g;
            }
            // +y
            let j = nb[2 * na + aid];
            if j >= 0 {
                let jj = j as usize;
                let dVf = 0.5 * (dV[aid] + dV[jj]);
                let g = rho * ay * dVf / dy;
                p_diag[aid] += g;
                p_coef[2 * na + aid] = -g;
                p_nb[2 * na + aid] = j;
                p_diag[jj] += g;
                p_coef[3 * na + jj] = -g;
                p_nb[3 * na + jj] = aid as i32;
            }
            // +z
            let j = nb[4 * na + aid];
            if j >= 0 {
                let jj = j as usize;
                let dVf = 0.5 * (dV[aid] + dV[jj]);
                let g = rho * az * dVf / dz;
                p_diag[aid] += g;
                p_coef[4 * na + aid] = -g;
                p_nb[4 * na + aid] = j;
                p_diag[jj] += g;
                p_coef[5 * na + jj] = -g;
                p_nb[5 * na + jj] = aid as i32;
            }
        }
        // pressure correction RHS
        let mut p_rhs = vec![0.0f64; na];
        for i in 0..na {
            p_rhs[i] = -div[i];
        }
        let pm = MatrixLite {
            na,
            diag: p_diag,
            rhs: p_rhs,
            nb: p_nb.clone(),
            coef: p_coef.clone(),
        };
        p_corr.fill(0.0);
        let (pit, pres) = pcg_ssor(&pm, &mut p_corr, 1e-4, 500);
        last_p_iters = pit;
        if outer < 6 { eprintln!("[steady]   p_solve iters={} res={:.3e}", pit, pres); }

        let max_pc = p_corr.iter().map(|&x| x.abs()).fold(0.0f64, f64::max);
        if outer % 10 == 0 || outer < 2 {
            eprintln!("[steady]   max|p_corr|={:.4} Pa", max_pc);
        }
        // Update pressure
        for i in 0..na {
            p[i] += alpha_p * p_corr[i];
        }

        // Correct face fluxes
        for aid in 0..na {
            let j = nb[aid];
            if j >= 0 {
                let jj = j as usize;
                let dVf = 0.5 * (dV[aid] + dV[jj]);
                let g = rho * ax * dVf / dx;
                fx[aid] += g * (p_corr[aid] - p_corr[jj]);
            }
            let j = nb[2 * na + aid];
            if j >= 0 {
                let jj = j as usize;
                let dVf = 0.5 * (dV[aid] + dV[jj]);
                let g = rho * ay * dVf / dy;
                fy[aid] += g * (p_corr[aid] - p_corr[jj]);
            }
            let j = nb[4 * na + aid];
            if j >= 0 {
                let jj = j as usize;
                let dVf = 0.5 * (dV[aid] + dV[jj]);
                let g = rho * az * dVf / dz;
                fz[aid] += g * (p_corr[aid] - p_corr[jj]);
            }
            if ftype[aid] == 3 {
                fout[aid] += g_out[aid] * p_corr[aid];
            }
        }

        // Standard SIMPLE velocity correction: u = u* - dV * grad(p')
        for aid in 0..na {
            let pe = match nb[aid] {
                j if j >= 0 => 0.5 * (p_corr[aid] + p_corr[j as usize]),
                _ if ftype[aid] == 3 => 0.0,
                _ => p_corr[aid],
            };
            let pw = match nb[na + aid] {
                j if j >= 0 => 0.5 * (p_corr[aid] + p_corr[j as usize]),
                _ => p_corr[aid],
            };
            let pn = match nb[2 * na + aid] {
                j if j >= 0 => 0.5 * (p_corr[aid] + p_corr[j as usize]),
                _ => p_corr[aid],
            };
            let ps = match nb[3 * na + aid] {
                j if j >= 0 => 0.5 * (p_corr[aid] + p_corr[j as usize]),
                _ => p_corr[aid],
            };
            let pu = match nb[4 * na + aid] {
                j if j >= 0 => 0.5 * (p_corr[aid] + p_corr[j as usize]),
                _ => p_corr[aid],
            };
            let pd = match nb[5 * na + aid] {
                j if j >= 0 => 0.5 * (p_corr[aid] + p_corr[j as usize]),
                _ => p_corr[aid],
            };
            u[aid] -= dV[aid] * (pe - pw) / dx;
            v[aid] -= dV[aid] * (pn - ps) / dy;
            w[aid] -= dV[aid] * (pu - pd) / dz;
        }

        if outer % 10 == 0 || outer == max_outer - 1 {
            // exact unrelaxed momentum residual with current pressure and code face fluxes
            let mut mm = 0.0f64; let mut loc = 0usize; let mut maxpg = 0usize;
            let mut scale = 1e-30f64;
            for aid in 0..na {
                let mut pe = p[aid]; let mut pw = p[aid];
                if nb[aid] >= 0 { pe = 0.5 * (p[aid] + p[nb[aid] as usize]); } else if ftype[aid] == 3 { pe = 0.0; }
                if nb[na + aid] >= 0 { pw = 0.5 * (p[aid] + p[nb[na + aid] as usize]); }
                let mut lhs = a_p[aid] * u[aid];
                for d in 0..6 { let j = nb[d * na + aid]; if j >= 0 { lhs += coef[d * na + aid] * u[j as usize]; } }
                let mut rhs = -ax * (pe - pw);
                if nb[na + aid] < 0 && ftype[na + aid] == 2 {
                    let dd = 2.0 * mu * ax / dx;
                    rhs += (dd + fin_cell) * u_in_avg;
                }
                let resid = (lhs - rhs).abs();
                if resid > mm { mm = resid; loc = aid; }
                scale = scale.max((a_p[aid] * u[aid]).abs());
                if resid > mm || (loc == aid && resid > 1e-9) { let _ = &mut maxpg; }
            }
            let gi = gidx[loc] as usize;
            // Also flux mismatch max overall
            let mut fmm = 0.0f64; let mut fmi = 0usize;
            for aid in 0..na {
                if let j = nb[aid] { if j >= 0 { let jj = j as usize;
                    let d = (fx[aid] / (rho * ax) - 0.5 * (u[aid] + u[jj])).abs();
                    if d > fmm { fmm = d; fmi = aid; }
                }}
            }
            let gif = gidx[fmi] as usize;
            eprintln!("[steady]   DIAG2 outer {} max_unrel_res={:.3e} rel={:.3e} at ix={} iy={} iz={}; flux_mis={:.3e} at ix={} iy={} iz={}",
                outer, mm, mm / scale, gi % nx, (gi / nx) % ny, gi / (nx * ny), fmm, gif % nx, (gif / nx) % ny, gif / (nx * ny));
        }

        // Convergence metrics
        let mut max_du = 0.0f64;
        let mut max_uvw = 1e-30f64;
        let mut max_i = 0usize;
        let mut max_comp = 0u8;
        for i in 0..na {
            let d1 = (u[i] - u_old[i]).abs();
            let d2 = (v[i] - v_old[i]).abs();
            let d3 = (w[i] - w_old[i]).abs();
            if d1 > max_du { max_du = d1; max_i = i; max_comp = 1; }
            if d2 > max_du { max_du = d2; max_i = i; max_comp = 2; }
            if d3 > max_du { max_du = d3; max_i = i; max_comp = 3; }
            max_uvw = max_uvw.max(u[i].abs()).max(v[i].abs()).max(w[i].abs());
        }
        let rel_change = max_du / max_uvw.max(1e-12);
        if outer % 20 == 0 && outer >= 15 {
            let gi = gidx[max_i] as usize;
            eprintln!("[steady]   max_du={:.4e} comp={} cell i={} ix={} iy={} iz={} u={:.4} v={:.4} w={:.4}",
                max_du, max_comp, gi, gi % nx, (gi / nx) % ny, gi / (nx * ny), u[max_i], v[max_i], w[max_i]);
        }
        // recompute divergence after correction
        let mut mass_res = 0.0f64;
        for aid in 0..na {
            let mut dv = 0.0;
            let j = nb[aid];
            if j >= 0 {
                dv += fx[aid];
            } else if ftype[aid] == 3 {
                dv += fout[aid];
            }
            let j = nb[na + aid];
            if j >= 0 {
                dv -= fx[j as usize];
            } else if ftype[na + aid] == 2 {
                dv -= fin_cell;
            }
            let j = nb[2 * na + aid];
            if j >= 0 {
                dv += fy[aid];
            }
            let j = nb[3 * na + aid];
            if j >= 0 {
                dv -= fy[j as usize];
            }
            let j = nb[4 * na + aid];
            if j >= 0 {
                dv += fz[aid];
            }
            let j = nb[5 * na + aid];
            if j >= 0 {
                dv -= fz[j as usize];
            }
            mass_res = mass_res.max(dv.abs());
        }
        last_rel_change = rel_change;
        last_mass_res = mass_res / mdot.max(1e-30);
        if outer % 25 == 0 || outer < 3 || rel_change < 10.0 * tol {
            let pin: f64 = (0..na)
                .filter(|&i| ftype[na + i] == 2 || (gidx[i] as usize) % nx == 0)
                .map(|i| p[i])
                .sum::<f64>()
                / n_inlet as f64;
            let pout: f64 = (0..na)
                .filter(|&i| (gidx[i] as usize) % nx == nx - 1)
                .map(|i| p[i])
                .sum::<f64>()
                / n_outlet as f64;
            eprintln!("[steady] outer {} rel_du={:.3e} mass_res={:.3e} p_in={:.1} Pa p_out={:.1} Pa dp={:.1} Pa p_iters={}",
                      outer, rel_change, last_mass_res, pin, pout, pin - pout, last_p_iters);
        }
        if outer >= avg_start {
            for i in 0..na {
                u_avg[i] += u[i];
                v_avg[i] += v[i];
                w_avg[i] += w[i];
                p_avg[i] += p[i];
            }
            let mut sout = 0.0f64;
            for i in 0..na { if ftype[i] == 3 { sout += fout[i]; } }
            avg_out_flux += sout;
            avg_count += 1;
        }
        let pc_ok = max_pc < 1.5;
        if rel_change < tol && last_mass_res < 1e-5 && pc_ok {
            converged = true;
            break;
        }
    }

    // Save final instantaneous fields, then substitute pseudo-time averages if available
    let u_fin = u.clone();
    let v_fin = v.clone();
    let w_fin = w.clone();
    let p_fin = p.clone();
    let mut avg_used = 0usize;
    if avg_count > 0 {
        let c = avg_count as f64;
        for i in 0..na {
            u[i] = u_avg[i] / c;
            v[i] = v_avg[i] / c;
            w[i] = w_avg[i] / c;
            p[i] = p_avg[i] / c;
        }
        avg_used = avg_count;
        eprintln!("[steady] using pseudo-time average of last {} outer iterations (from outer {})", avg_count, avg_start);
    }

    // Diagnostics: final momentum residual with updated pressure and flux mismatch
    {
        let mut max_mom = 0.0f64;
        let mut max_flux_diff = 0.0f64;
        let mut n_big = 0usize;
        for aid in 0..na {
            let gi = gidx[aid] as usize;
            let ix = gi % nx; let iy = (gi / nx) % ny; let iz = gi / (nx * ny);
            let mut sum = 0.0f64;
            for d in 0..6 { let j = nb[d * na + aid]; if j >= 0 { sum -= coef[d * na + aid] * u[j as usize]; } }
            let mut ap = diag[aid] * alpha_u;
            let mut p_e = p[aid]; let mut p_w = p[aid];
            if nb[aid] >= 0 { p_e = 0.5 * (p[aid] + p[nb[aid] as usize]); } else if ftype[aid] == 3 { p_e = 0.0; }
            if nb[na + aid] >= 0 { p_w = 0.5 * (p[aid] + p[nb[na + aid] as usize]); }
            let _ = ap;
            let lhs = diag[aid] * u[aid] + sum;
            let rhs_cur = -ax * (p_e - p_w);
            let _ = (lhs, rhs_cur);
            let _ = &mut ap;
            if let (true, _) = (ix == 60 && iy == 2 && iz == 5, true) {
                if fx[aid] != 0.0 { max_flux_diff = max_flux_diff.max(0.0); }
            }
            let _ = (ix, iy, iz);
            max_mom = max_mom.max(0.0);
            let _ = &mut n_big;
        }
        let _ = (max_mom, max_flux_diff, n_big);
    }

    // Compute plane mass balance and pressure drop metrics
    let pin: f64 = (0..na)
        .filter(|&i| ftype[na + i] == 2)
        .map(|i| p[i])
        .sum::<f64>()
        / n_inlet as f64;
    let pout: f64 = (0..na)
        .filter(|&i| (gidx[i] as usize) % nx == nx - 1)
        .map(|i| p[i])
        .sum::<f64>()
        / n_outlet as f64;
    let mut sum_out = 0.0f64;
    for i in 0..na {
        if ftype[i] == 3 {
            sum_out += fout[i];
        }
    }
    if avg_used > 0 {
        sum_out = avg_out_flux / avg_used as f64;
    }
    let mass_bal_pct = (sum_out - mdot) / mdot * 100.0;

    // Write snapshot in V3D1 format for process_flow/CHT. Velocities in physical m/s,
    // pressure stored as p/rho (so process_flow's rho*U^2*p_field gives exact Pa when U~1).
    let out_dir = PathBuf::from(&cfg.out_dir);
    fs::create_dir_all(&out_dir).map_err(|e| e.to_string())?;
    let solid_arr: Vec<u8> = (0..n).map(|i| if idg[i] >= 0 { 0u8 } else { 1u8 }).collect();
    let build_snapshot = |uu: &Vec<f64>, vv: &Vec<f64>, ww: &Vec<f64>, pp: &Vec<f64>| -> Vec<u8> {
        let mut u_arr = vec![0.0f32; n];
        let mut v_arr = vec![0.0f32; n];
        let mut w_arr = vec![0.0f32; n];
        let mut sp_arr = vec![0.0f32; n];
        let rr_arr = vec![1.0f32; n];
        let mut p_arr = vec![0.0f32; n];
        for (aid, &gi) in gidx.iter().enumerate() {
            let i = gi as usize;
            u_arr[i] = uu[aid] as f32;
            v_arr[i] = vv[aid] as f32;
            w_arr[i] = ww[aid] as f32;
            sp_arr[i] = ((uu[aid] * uu[aid] + vv[aid] * vv[aid] + ww[aid] * ww[aid]).sqrt()) as f32;
            p_arr[i] = (pp[aid] / rho) as f32;
        }
        let mut bytes_out: Vec<u8> = Vec::with_capacity(24 + 6 * n * 4 + n);
        bytes_out.extend_from_slice(b"V3D1");
        bytes_out.extend_from_slice(&(nx as u32).to_le_bytes());
        bytes_out.extend_from_slice(&(ny as u32).to_le_bytes());
        bytes_out.extend_from_slice(&(nz as u32).to_le_bytes());
        bytes_out.extend_from_slice(&(out_iter as u64).to_le_bytes());
        for arr in [&u_arr, &v_arr, &w_arr, &sp_arr, &rr_arr, &p_arr] {
            for &val in arr.iter() {
                bytes_out.extend_from_slice(&val.to_le_bytes());
            }
        }
        bytes_out.extend_from_slice(&solid_arr);
        bytes_out
    };
    let bytes_avg = build_snapshot(&u, &v, &w, &p);
    let bytes_fin = build_snapshot(&u_fin, &v_fin, &w_fin, &p_fin);
    fs::write(out_dir.join("snapshot_avg_3d.bin"), &bytes_avg).map_err(|e| e.to_string())?;
    fs::write(out_dir.join("snapshot_3d.bin"), &bytes_fin).map_err(|e| e.to_string())?;

    #[derive(Serialize)]
    struct SteadyMeta {
        id: String,
        solver: String,
        grid: [u32; 3],
        fluid_cells: usize,
        inlet_cells: usize,
        outlet_cells: usize,
        mass_flow_target_kg_s: f64,
        mass_flow_out_kg_s: f64,
        mass_balance_error_pct: f64,
        p_inlet_pa: f64,
        p_outlet_pa: f64,
        dp_pa: f64,
        dp_kpa: f64,
        outer_iterations: usize,
        converged: bool,
        rel_velocity_change: f64,
        mass_residual_rel: f64,
        last_pressure_iters: usize,
        u_inlet_avg_m_s: f64,
        mu_pa_s: f64,
        rho_kg_m3: f64,
        grid_spacing_m: [f64; 3],
        avg_outer_count: usize,
        avg_last_requested: usize,
    }
    let meta = SteadyMeta {
        id: cfg.id.clone(),
        solver: "steady SIMPLE FVM (collocated Rhie-Chow, line-GS GMRES)".to_string(),
        grid: [nx as u32, ny as u32, nz as u32],
        fluid_cells: na,
        inlet_cells: n_inlet,
        outlet_cells: n_outlet,
        mass_flow_target_kg_s: mdot,
        mass_flow_out_kg_s: sum_out,
        mass_balance_error_pct: mass_bal_pct,
        p_inlet_pa: pin,
        p_outlet_pa: pout,
        dp_pa: pin - pout,
        dp_kpa: (pin - pout) / 1000.0,
        outer_iterations: out_iter,
        converged,
        rel_velocity_change: last_rel_change,
        mass_residual_rel: last_mass_res,
        last_pressure_iters: last_p_iters,
        u_inlet_avg_m_s: u_in_avg,
        mu_pa_s: mu,
        rho_kg_m3: rho,
        grid_spacing_m: [dx, dy, dz],
        avg_outer_count: avg_used,
        avg_last_requested: avg_last,
    };
    let j = serde_json::to_string_pretty(&meta).map_err(|e| e.to_string())?;
    fs::write(out_dir.join("meta.json"), format!("{j}\n")).map_err(|e| e.to_string())?;
    eprintln!(
        "[steady] {} done conv={} iters={} mass_err={:.4}% dp={:.3} kPa",
        cfg.id,
        converged,
        out_iter,
        mass_bal_pct,
        (pin - pout) / 1000.0
    );
    Ok(())
}
