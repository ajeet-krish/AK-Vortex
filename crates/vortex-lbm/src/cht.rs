//! Steady conjugate heat transfer (CHT) finite-volume solver on a Cartesian
//! voxel grid, driven by a time-averaged AK-Vortex 3D LBM velocity snapshot.
//!
//! Solved equation per active cell (solid or fluid):
//!   sum_faces [ C_f (T_i - T_j) + m_dot_f cp T_upwind ] = Q_source
//! With fluid advection from the corrected LBM velocity field, 6061-T6
//! conduction in the base and lid, harmonic fluid/solid face conductivity, and
//! an optional contact conductance on the Z = 14.0 mm base/lid interface.

use rayon::prelude::*;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};
use vortex_ir::{parse_stl_bytes, Point3};

use crate::voxelizer::voxelize_stl_triangles;

#[derive(Debug, Clone, Deserialize)]
pub struct ChtGrid {
    pub nx: u32,
    pub ny: u32,
    pub nz: u32,
    pub lx: f64,
    pub ly: f64,
    pub lz: f64,
}

#[derive(Debug, Clone, Deserialize)]
pub struct ChtStl {
    pub base: String,
    pub lid: String,
    pub fluid: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct ChtTransform {
    pub scale: f64,
    pub offset: [f64; 3],
}

#[derive(Debug, Clone, Deserialize)]
pub struct ChtFlow {
    pub snapshot: String,
    pub lbm_nx: u32,
    pub lbm_ny: u32,
    pub lbm_nz: u32,
    pub lbm_origin_m: [f64; 3],
    pub lbm_spacing_m: f64,
    #[serde(default)]
    pub lbm_spacing_xyz: Option<[f64; 3]>,
    pub mass_flow_kg_s: f64,
    pub rho: f64,
    pub cp: f64,
    pub mu: f64,
    pub k_fluid: f64,
}

#[derive(Debug, Clone, Deserialize)]
pub struct ChtSolid {
    pub k_base: f64,
    pub k_lid: f64,
}

#[derive(Debug, Clone, Deserialize)]
pub struct ChtPad {
    pub x0: f64,
    pub x1: f64,
    pub y0: f64,
    pub y1: f64,
    pub power_w: f64,
}

#[derive(Debug, Clone, Deserialize)]
pub struct ChtThermal {
    pub t_inlet_c: f64,
    pub pad1: ChtPad,
    pub pad2: ChtPad,
    #[serde(default)]
    pub contact_conductance_w_m2k: Option<f64>,
    #[serde(default)]
    pub bonded: bool,
    #[serde(default)]
    pub contact_sweep: Option<Vec<String>>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct ChtOutput {
    pub out_dir: String,
    #[serde(default)]
    pub save_field: bool,
    #[serde(default)]
    pub tag: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct ChtConfig {
    pub id: String,
    pub grid: ChtGrid,
    pub stl: ChtStl,
    pub transform: ChtTransform,
    pub flow: ChtFlow,
    pub solid: ChtSolid,
    pub thermal: ChtThermal,
    pub output: ChtOutput,
}

struct LbmSnap {
    nx: usize,
    ny: usize,
    nz: usize,
    u: Vec<f32>,
    v: Vec<f32>,
    w: Vec<f32>,
    solid: Vec<u8>,
}

fn read_lbm_snapshot(path: &str) -> Result<LbmSnap, String> {
    let bytes = fs::read(path).map_err(|e| format!("cannot read {path}: {e}"))?;
    if bytes.len() < 24 || &bytes[0..4] != b"V3D1" {
        return Err(format!("bad snapshot header in {path}"));
    }
    let nx = u32::from_le_bytes(bytes[4..8].try_into().unwrap()) as usize;
    let ny = u32::from_le_bytes(bytes[8..12].try_into().unwrap()) as usize;
    let nz = u32::from_le_bytes(bytes[12..16].try_into().unwrap()) as usize;
    let n = nx * ny * nz;
    let need = 24 + 6 * n * 4 + n;
    if bytes.len() < need {
        return Err(format!(
            "snapshot truncated: need {need}, got {}",
            bytes.len()
        ));
    }
    let f32_slice = |offset: usize| -> Vec<f32> {
        let mut v = vec![0.0f32; n];
        for (i, item) in v.iter_mut().enumerate() {
            let o = offset + i * 4;
            *item = f32::from_le_bytes(bytes[o..o + 4].try_into().unwrap());
        }
        v
    };
    let u = f32_slice(24);
    let v = f32_slice(24 + n * 4);
    let w = f32_slice(24 + 2 * n * 4);
    // speed, rho, pressure skipped
    let solid_off = 24 + 6 * n * 4;
    let solid = bytes[solid_off..solid_off + n].to_vec();
    Ok(LbmSnap {
        nx,
        ny,
        nz,
        u,
        v,
        w,
        solid,
    })
}

fn voxelize_body(
    path: &str,
    nx: u32,
    ny: u32,
    nz: u32,
    lx: f64,
    ly: f64,
    lz: f64,
    scale: f64,
    offset: [f64; 3],
) -> Result<Vec<u8>, String> {
    let bytes = fs::read(path).map_err(|e| format!("cannot read STL {path}: {e}"))?;
    let geom = parse_stl_bytes(path, &bytes)?;
    let tris: Vec<[Point3; 3]> = geom
        .triangles
        .iter()
        .map(|tri| {
            tri.map(|p| {
                Point3::new(
                    p.x * scale + offset[0],
                    p.y * scale + offset[1],
                    p.z * scale + offset[2],
                )
            })
        })
        .collect();
    let n = (nx as usize) * (ny as usize) * (nz as usize);
    let mut mask = vec![0u8; n];
    voxelize_stl_triangles(&tris, nx, ny, nz, lx, ly, lz, &mut mask);
    Ok(mask)
}

#[derive(Clone)]
struct Matrix {
    na: usize,
    diag: Vec<f32>,
    rhs: Vec<f32>,
    nb: Vec<i32>,
    coef: Vec<f32>,
}

fn matvec(m: &Matrix, x: &[f32], y: &mut [f32]) {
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

fn dot(a: &[f32], b: &[f32]) -> f64 {
    a.par_iter()
        .zip(b.par_iter())
        .map(|(&x, &y)| (x as f64) * (y as f64))
        .sum()
}

fn norm2(a: &[f32]) -> f64 {
    a.par_iter()
        .map(|&x| (x as f64) * (x as f64))
        .sum::<f64>()
        .sqrt()
}

fn ssor_apply(m: &Matrix, r: &[f32], out: &mut [f32]) {
    let na = m.na;
    let omega: f32 = 1.0;
    // forward solve (D/omega + L) y = r
    for i in 0..na {
        let mut sum = r[i];
        for &d in &[1usize, 3, 5] {
            let j = m.nb[d * na + i];
            if j >= 0 {
                sum -= m.coef[d * na + i] * out[j as usize];
            }
        }
        out[i] = sum * omega / m.diag[i].max(1e-30);
    }
    // backward solve (D/omega + U) x = (D/omega) y
    for i in (0..na).rev() {
        let yi = out[i] * m.diag[i] / omega;
        let mut sum = yi;
        for &d in &[0usize, 2, 4] {
            let j = m.nb[d * na + i];
            if j >= 0 {
                sum -= m.coef[d * na + i] * out[j as usize];
            }
        }
        out[i] = sum * omega / m.diag[i].max(1e-30);
    }
}

fn line_gs_apply(m: &Matrix, columns: &[Vec<i32>], r: &[f32], out: &mut [f32]) {
    let na = m.na;
    let mut rhs_seg: Vec<f64> = Vec::with_capacity(64);
    let mut cprime: Vec<f64> = Vec::with_capacity(64);
    let mut dprime: Vec<f64> = Vec::with_capacity(64);
    let mut seg: Vec<usize> = Vec::with_capacity(64);
    // Forward line Gauss-Seidel (lower xy neighbors updated)
    for col in columns.iter() {
        let mut k = 0usize;
        while k < col.len() {
            // find segment of contiguous z cells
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
            rhs_seg.clear(); cprime.clear(); dprime.clear();
            for (idx, &i) in seg.iter().enumerate() {
                let mut sum = r[i] as f64;
                for &d in &[1usize, 3] {
                    let j = m.nb[d * na + i];
                    if j >= 0 {
                        sum -= (m.coef[d * na + i] as f64) * (out[j as usize] as f64);
                    }
                }
                let a = if idx > 0 { m.coef[5 * na + i] as f64 } else { 0.0 };
                let b = m.diag[i] as f64;
                let c = if idx + 1 < ns { m.coef[4 * na + i] as f64 } else { 0.0 };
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
            // back substitution within segment
            for idx in (0..ns).rev() {
                let val = if idx + 1 < ns {
                    dprime[idx] - cprime[idx] * (out[seg[idx + 1]] as f64)
                } else {
                    dprime[idx]
                };
                out[seg[idx]] = val as f32;
            }
        }
    }
    // Backward line Gauss-Seidel (upper xy neighbors updated)
    // Use a temp copy of forward result for RHS
    let y: Vec<f32> = out.to_vec();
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
            cprime.clear(); dprime.clear();
            for (idx, &i) in seg.iter().enumerate() {
                let mut sum = y[i] as f64;
                for &d in &[0usize, 2] {
                    let j = m.nb[d * na + i];
                    if j >= 0 {
                        sum -= (m.coef[d * na + i] as f64) * (out[j as usize] as f64);
                    }
                }
                let a = if idx > 0 { m.coef[5 * na + i] as f64 } else { 0.0 };
                let b = m.diag[i] as f64;
                let c = if idx + 1 < ns { m.coef[4 * na + i] as f64 } else { 0.0 };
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
                    dprime[idx] - cprime[idx] * (out[seg[idx + 1]] as f64)
                } else {
                    dprime[idx]
                };
                out[seg[idx]] = val as f32;
            }
        }
    }
}

fn gmres_solve(m_orig: &Matrix, columns: &[Vec<i32>], x_orig: &mut Vec<f32>, tol: f64, restart: usize, max_iter: usize) -> (usize, f64) {
    let na = m_orig.na;
    // Symmetric diagonal scaling: A' = D^-1/2 A D^-1/2, y = D^1/2 x, b' = D^-1/2 b.
    let inv_sqrt: Vec<f32> = m_orig.diag.iter().map(|&d| 1.0 / (d.max(1e-30) as f64).sqrt() as f32).collect();
    let sqrt_d: Vec<f32> = m_orig.diag.iter().map(|&d| (d.max(1e-30) as f64).sqrt() as f32).collect();
    let mut m = m_orig.clone();
    for i in 0..na {
        m.diag[i] = 1.0;
        m.rhs[i] = m_orig.rhs[i] * inv_sqrt[i];
    }
    for d in 0..6 {
        for i in 0..na {
            let j = m_orig.nb[d * na + i];
            if j >= 0 {
                m.coef[d * na + i] = m_orig.coef[d * na + i] * inv_sqrt[i] * inv_sqrt[j as usize];
            }
        }
    }
    let m = &m;
    let mut x: Vec<f32> = (0..na).map(|i| x_orig[i] * sqrt_d[i]).collect();
    let mut ax = vec![0.0f32; na];
    matvec(m, &x, &mut ax);
    let mut r: Vec<f32> = (0..na).map(|i| m.rhs[i] - ax[i]).collect();
    let bnorm = norm2(&m.rhs).max(1e-30);
    let mut beta = norm2(&r);
    if beta / bnorm < tol {
        for i in 0..na { x_orig[i] = x[i] * inv_sqrt[i]; }
        return (0, beta / bnorm);
    }
    let mdim = restart;
    let mut v: Vec<Vec<f32>> = Vec::with_capacity(mdim + 1);
    let mut h = vec![vec![0.0f64; mdim]; mdim + 1];
    let mut cs = vec![0.0f64; mdim];
    let mut sn = vec![0.0f64; mdim];
    let mut g = vec![0.0f64; mdim + 1];
    let mut total_iters = 0usize;
    let mut z = vec![0.0f32; na];
    let mut w = vec![0.0f32; na];
    let mut xwork = vec![0.0f32; na];

    'restart: loop {
        let mut v0: Vec<f32> = r.iter().map(|&val| val / (beta as f32)).collect();
        v.clear();
        v.push(v0);
        for j in 0..=mdim { g[j] = 0.0; }
        g[0] = beta;
        let mut k_used = 0usize;
        for j in 0..mdim {
            total_iters += 1;
            // z = M^{-1} V_j
            line_gs_apply(m, columns, &v[j], &mut z);
            // w = A z
            matvec(m, &z, &mut w);
            for i in 0..=j {
                let mut hij = 0.0f64;
                for t in 0..na {
                    hij += (w[t] as f64) * (v[i][t] as f64);
                }
                h[i][j] = hij;
                let hf = hij as f32;
                for t in 0..na {
                    w[t] -= hf * v[i][t];
                }
            }
            let mut hnext = 0.0f64;
            for t in 0..na {
                hnext += (w[t] as f64) * (w[t] as f64);
            }
            hnext = hnext.sqrt();
            h[j + 1][j] = hnext;
            if hnext > 1e-30 {
                let inv = (1.0 / hnext) as f32;
                let vj1: Vec<f32> = w.iter().map(|&val| val * inv).collect();
                v.push(vj1);
            } else {
                v.push(vec![0.0f32; na]);
            }
            // apply previous Givens
            for i in 0..j {
                let tmp = cs[i] * h[i][j] + sn[i] * h[i + 1][j];
                h[i + 1][j] = -sn[i] * h[i][j] + cs[i] * h[i + 1][j];
                h[i][j] = tmp;
            }
            let denom = (h[j][j] * h[j][j] + h[j + 1][j] * h[j + 1][j]).sqrt().max(1e-30);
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
        // back substitution H y = g
        let mut y = vec![0.0f64; k_used];
        for ii in (0..k_used).rev() {
            let mut sum = g[ii];
            for jj in (ii + 1)..k_used {
                sum -= h[ii][jj] * y[jj];
            }
            y[ii] = sum / h[ii][ii].max(1e-30);
        }
        // x += M^{-1} (sum_i y_i V_i)
        for t in 0..na {
            xwork[t] = 0.0;
        }
        for i in 0..k_used {
            let yi = y[i] as f32;
            for t in 0..na {
                xwork[t] += yi * v[i][t];
            }
        }
        line_gs_apply(m, columns, &xwork, &mut z);
        for t in 0..na {
            x[t] += z[t];
        }
        // recompute true residual
        matvec(m, &x, &mut ax);
        for t in 0..na {
            r[t] = m.rhs[t] - ax[t];
        }
        beta = norm2(&r);
        let rel = beta / bnorm;
        eprintln!("[cht]   gmres iter {} rel_res {:.3e}", total_iters, rel);
        if rel < tol || total_iters >= max_iter {
            for i in 0..na { x_orig[i] = x[i] * inv_sqrt[i]; }
            return (total_iters, rel);
        }
    }
}

fn bicgstab(m: &Matrix, x: &mut Vec<f32>, tol: f64, max_iter: usize) -> (usize, f64) {
    let na = m.na;
    let mut ax = vec![0.0f32; na];
    matvec(m, x, &mut ax);
    let mut r: Vec<f32> = (0..na).map(|i| m.rhs[i] - ax[i]).collect();
    let bnorm = norm2(&m.rhs).max(1e-30);
    if norm2(&r) / bnorm < tol {
        return (0, norm2(&r) / bnorm);
    }
    let r_hat = r.clone();
    let mut p = vec![0.0f32; na];
    let mut v = vec![0.0f32; na];
    let mut s = vec![0.0f32; na];
    let mut t = vec![0.0f32; na];
    let mut phat = vec![0.0f32; na];
    let mut shat = vec![0.0f32; na];
    let mut rho_old = 1.0f64;
    let mut alpha = 1.0f64;
    let mut omega = 1.0f64;
    let mut rho_new = 1.0f64;

    for iter in 1..=max_iter {
        rho_new = dot(&r_hat, &r);
        if rho_new.abs() < 1e-30 {
            break;
        }
        let beta = (rho_new / rho_old) * (alpha / omega);
        p.par_iter_mut()
            .zip(v.par_iter())
            .zip(r.par_iter())
            .for_each(|((pi, vi), ri)| {
                *pi = *ri + (beta as f32) * (*pi - (omega as f32) * *vi);
            });
        ssor_apply(m, &p, &mut phat);
        matvec(m, &phat, &mut v);
        let rv = dot(&r_hat, &v);
        if rv.abs() < 1e-30 {
            break;
        }
        alpha = rho_new / rv;
        s.par_iter_mut()
            .zip(r.par_iter())
            .zip(v.par_iter())
            .for_each(|((si, ri), vi)| {
                *si = *ri - (alpha as f32) * *vi;
            });
        let snorm = norm2(&s);
        if snorm / bnorm < tol {
            for i in 0..na {
                x[i] += (alpha as f32) * phat[i];
            }
            return (iter, snorm / bnorm);
        }
        ssor_apply(m, &s, &mut shat);
        matvec(m, &shat, &mut t);
        let tt = dot(&t, &t);
        if tt.abs() < 1e-30 {
            break;
        }
        omega = dot(&t, &s) / tt;
        for i in 0..na {
            x[i] += (alpha as f32) * phat[i] + (omega as f32) * shat[i];
            r[i] = s[i] - (omega as f32) * t[i];
        }
        let rn = norm2(&r) / bnorm;
        if iter % 250 == 0 {
            eprintln!("[cht]   bicgstab iter {iter} rel_res {rn:.3e}");
        }
        if !rn.is_finite() {
            return (iter, rn);
        }
        if rn < tol {
            return (iter, rn);
        }
        rho_old = rho_new;
    }
    let rel = norm2(&r) / bnorm;
    (max_iter, rel)
}

fn pcg_solve(
    na: usize,
    diag: &[f32],
    nb: &[i32],
    coef: &[f32],
    rhs: &[f32],
    tol: f64,
    max_iter: usize,
) -> (Vec<f32>, usize, f64) {
    let mut x = vec![0.0f32; na];
    let mut r = rhs.to_vec();
    let bnorm = norm2(rhs).max(1e-30);
    if bnorm < 1e-30 {
        return (x, 0, 0.0);
    }
    let inv_diag: Vec<f32> = diag.iter().map(|&d| 1.0 / d.max(1e-30)).collect();
    let mut z: Vec<f32> = (0..na).map(|i| r[i] * inv_diag[i]).collect();
    let mut p = z.clone();
    let mut ap = vec![0.0f32; na];
    let mut rz_old = dot(&r, &z);
    for iter in 1..=max_iter {
        // ap = A p (symmetric 7-point)
        ap.par_iter_mut().enumerate().for_each(|(i, api)| {
            let mut s = diag[i] * p[i];
            for d in 0..6 {
                let j = nb[d * na + i];
                if j >= 0 {
                    s += coef[d * na + i] * p[j as usize];
                }
            }
            *api = s;
        });
        let pap = dot(&p, &ap);
        if pap.abs() < 1e-30 {
            break;
        }
        let alpha = rz_old / pap;
        for i in 0..na {
            x[i] += (alpha as f32) * p[i];
            r[i] -= (alpha as f32) * ap[i];
        }
        let rn = norm2(&r) / bnorm;
        if rn < tol {
            return (x, iter, rn);
        }
        z.par_iter_mut().enumerate().for_each(|(i, zi)| {
            *zi = r[i] * inv_diag[i];
        });
        let rz_new = dot(&r, &z);
        if rz_old.abs() < 1e-30 {
            break;
        }
        let beta = rz_new / rz_old;
        for i in 0..na {
            p[i] = z[i] + (beta as f32) * p[i];
        }
        rz_old = rz_new;
    }
    let rel = norm2(&r) / bnorm;
    (x, max_iter, rel)
}

#[derive(Debug, Clone, Serialize)]
struct PadStats {
    n_cells: usize,
    area_m2: f64,
    t_max_c: f64,
    t_min_c: f64,
    t_mean_c: f64,
    delta_t_c: f64,
}

#[derive(Debug, Clone, Serialize)]
struct ChtSummary {
    id: String,
    tag: String,
    grid: [u32; 3],
    active_cells: usize,
    fluid_cells: usize,
    base_cells: usize,
    lid_cells: usize,
    contact_area_m2: f64,
    contact_conductance_w_m2k: Option<f64>,
    bonded: bool,
    pad1: PadStats,
    pad2: PadStats,
    t_max_overall_c: f64,
    t_out_mass_c: f64,
    delta_t_fluid_c: f64,
    q_in_w: f64,
    q_out_w: f64,
    energy_balance_error_pct: f64,
    mass_flow_target_kg_s: f64,
    mass_flow_out_kg_s: f64,
    mass_balance_error_pct: f64,
    peak_face_divergence_m3_s: f64,
    solver_iters: usize,
    solver_residual: f64,
    r_th_c_per_w: f64,
    velocity_scale_m_s: f64,
    mean_inlet_u_lu: f64,
}

fn stats_for_cells(t: &[f32], active_idx: &[i32], cell_area: f64) -> PadStats {
    let mut v: Vec<f64> = active_idx.iter().map(|&a| t[a as usize] as f64).collect();
    if v.is_empty() {
        return PadStats {
            n_cells: 0,
            area_m2: 0.0,
            t_max_c: 0.0,
            t_min_c: 0.0,
            t_mean_c: 0.0,
            delta_t_c: 0.0,
        };
    }
    v.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let n = v.len();
    let tmax = *v.last().unwrap();
    let tmin = *v.first().unwrap();
    let tmean = v.iter().sum::<f64>() / n as f64;
    PadStats {
        n_cells: n,
        area_m2: n as f64 * cell_area,
        t_max_c: tmax,
        t_min_c: tmin,
        t_mean_c: tmean,
        delta_t_c: tmax - tmin,
    }
}

pub fn run_cht(config_path: &str, out_override: Option<&str>) -> Result<(), String> {
    let txt =
        fs::read_to_string(config_path).map_err(|e| format!("cannot read {config_path}: {e}"))?;
    let cfg: ChtConfig = serde_json::from_str(&txt).map_err(|e| format!("bad config: {e}"))?;
    let gx = cfg.grid.nx as usize;
    let gy = cfg.grid.ny as usize;
    let gz = cfg.grid.nz as usize;
    let n = gx * gy * gz;
    let dx = cfg.grid.lx / gx as f64;
    let dy = cfg.grid.ly / gy as f64;
    let dz = cfg.grid.lz / gz as f64;
    let cell_vol = dx * dy * dz;
    let origin = [-cfg.grid.lx / 2.0, -cfg.grid.ly / 2.0, 0.0];

    eprintln!(
        "[cht] {} voxelizing base/lid/fluid on {}x{}x{} grid",
        cfg.id, gx, gy, gz
    );
    let base_mask = voxelize_body(
        &cfg.stl.base,
        cfg.grid.nx,
        cfg.grid.ny,
        cfg.grid.nz,
        cfg.grid.lx,
        cfg.grid.ly,
        cfg.grid.lz,
        cfg.transform.scale,
        cfg.transform.offset,
    )?;
    let lid_mask = voxelize_body(
        &cfg.stl.lid,
        cfg.grid.nx,
        cfg.grid.ny,
        cfg.grid.nz,
        cfg.grid.lx,
        cfg.grid.ly,
        cfg.grid.lz,
        cfg.transform.scale,
        cfg.transform.offset,
    )?;
    let fluid_mask = voxelize_body(
        &cfg.stl.fluid,
        cfg.grid.nx,
        cfg.grid.ny,
        cfg.grid.nz,
        cfg.grid.lx,
        cfg.grid.ly,
        cfg.grid.lz,
        cfg.transform.scale,
        cfg.transform.offset,
    )?;

    // phase: 0 inactive, 1 base solid, 2 lid solid, 3 fluid
    let mut phase = vec![0u8; n];
    let mut n_base = 0usize;
    let mut n_lid = 0usize;
    let mut n_fluid = 0usize;
    let mut overlap = 0usize;
    for i in 0..n {
        if fluid_mask[i] != 0 {
            phase[i] = 3;
            n_fluid += 1;
            if base_mask[i] != 0 || lid_mask[i] != 0 {
                overlap += 1;
            }
        } else if base_mask[i] != 0 {
            phase[i] = 1;
            n_base += 1;
        } else if lid_mask[i] != 0 {
            phase[i] = 2;
            n_lid += 1;
        }
    }
    eprintln!(
        "[cht] cells base={} lid={} fluid={} inactive={} overlap_fluid_solid={}",
        n_base,
        n_lid,
        n_fluid,
        n - n_base - n_lid - n_fluid,
        overlap
    );

    // active cell indexing
    let mut idgrid = vec![-1i32; n];
    let mut gidx: Vec<i32> = Vec::with_capacity(n_base + n_lid + n_fluid);
    for i in 0..n {
        if phase[i] != 0 {
            idgrid[i] = gidx.len() as i32;
            gidx.push(i as i32);
        }
    }
    let na = gidx.len();

    // Read LBM snapshot
    eprintln!("[cht] reading LBM snapshot {}", cfg.flow.snapshot);
    let snap = read_lbm_snapshot(&cfg.flow.snapshot)?;
    let ln = snap.nx * snap.ny * snap.nz;
    if snap.u.len() != ln {
        return Err("snapshot size mismatch".to_string());
    }
    // Mean inlet lattice velocity over the LBM x=0 fluid plane
    let mut inlet_u_sum = 0.0f64;
    let mut inlet_cnt = 0usize;
    let lnx = snap.nx;
    let lny = snap.ny;
    let lnz = snap.nz;
    for z in 0..lnz {
        for y in 0..lny {
            let idx = (z * lny + y) * lnx;
            if snap.solid[idx] == 0 {
                inlet_u_sum += snap.u[idx] as f64;
                inlet_cnt += 1;
            }
        }
    }
    let mean_inlet_u_lu = inlet_u_sum / inlet_cnt.max(1) as f64;

    // Thermal inlet face count at x = 0
    let mut n_inlet_faces = 0usize;
    for z in 0..gz {
        for y in 0..gy {
            if phase[(z * gy + y) * gx] == 3 {
                n_inlet_faces += 1;
            }
        }
    }
    if n_inlet_faces == 0 {
        return Err("no fluid cells at thermal grid x=0 inlet plane".to_string());
    }
    let q_target = cfg.flow.mass_flow_kg_s / cfg.flow.rho; // m^3/s
    let inlet_area_total = n_inlet_faces as f64 * dy * dz;
    let inlet_u_phys_target = q_target / inlet_area_total;
    let velocity_scale = inlet_u_phys_target / mean_inlet_u_lu.max(1e-12);
    eprintln!(
        "[cht] LBM inlet cells={} mean_u_lu={:.5} -> velocity scale={:.4} m/s per lattice unit, u_in_phys={:.4} m/s",
        inlet_cnt, mean_inlet_u_lu, velocity_scale, inlet_u_phys_target
    );

    // Interpolate LBM velocity to thermal fluid cells
    let mut ux = vec![0.0f32; n];
    let mut uy = vec![0.0f32; n];
    let mut uz = vec![0.0f32; n];
    let ldx = cfg.flow.lbm_spacing_m;
    let (lsx, lsy, lsz) = match cfg.flow.lbm_spacing_xyz {
        Some(a) => (a[0], a[1], a[2]),
        None => (cfg.flow.lbm_spacing_m, cfg.flow.lbm_spacing_m, cfg.flow.lbm_spacing_m),
    };
    let lox = cfg.flow.lbm_origin_m;
    let sample = |arr: &Vec<f32>, il: i32, iy: i32, iz: i32| -> f64 {
        if il < 0 || iy < 0 || iz < 0 || il >= lnx as i32 || iy >= lny as i32 || iz >= lnz as i32 {
            return 0.0;
        }
        let idx = ((iz as usize) * lny + (iy as usize)) * lnx + (il as usize);
        if snap.solid[idx] != 0 {
            0.0
        } else {
            arr[idx] as f64
        }
    };
    let mut u_vals: Vec<(usize, f32, f32, f32)> = Vec::with_capacity(n_fluid);
    for i in 0..n {
        if phase[i] != 3 {
            continue;
        }
        let ix = i % gx;
        let iy = (i / gx) % gy;
        let iz = i / (gx * gy);
        let x = origin[0] + (ix as f64 + 0.5) * dx;
        let y = origin[1] + (iy as f64 + 0.5) * dy;
        let z = origin[2] + (iz as f64 + 0.5) * dz;
        let fx = (x - lox[0]) / lsx - 0.5;
        let fy = (y - lox[1]) / lsy - 0.5;
        let fz = (z - lox[2]) / lsz - 0.5;
        let i0 = fx.floor() as i32;
        let j0 = fy.floor() as i32;
        let k0 = fz.floor() as i32;
        let tx = fx - i0 as f64;
        let ty = fy - j0 as f64;
        let tz = fz - k0 as f64;
        let mut su = 0.0;
        let mut sv = 0.0;
        let mut sw = 0.0;
        for (di, wx) in [(0i32, 1.0 - tx), (1i32, tx)] {
            for (dj, wy) in [(0i32, 1.0 - ty), (1i32, ty)] {
                for (dk, wz) in [(0i32, 1.0 - tz), (1i32, tz)] {
                    let w = wx * wy * wz;
                    su += w * sample(&snap.u, i0 + di, j0 + dj, k0 + dk);
                    sv += w * sample(&snap.v, i0 + di, j0 + dj, k0 + dk);
                    sw += w * sample(&snap.w, i0 + di, j0 + dj, k0 + dk);
                }
            }
        }
        let pu = (su * velocity_scale) as f32;
        let pv = (sv * velocity_scale) as f32;
        let pw = (sw * velocity_scale) as f32;
        ux[i] = pu;
        uy[i] = pv;
        uz[i] = pw;
        u_vals.push((i, pu, pv, pw));
    }
    drop(u_vals);

    // Face volume fluxes on the thermal fluid mask
    let face = |i: usize, dir: usize| -> usize {
        // dir 0:+x, 1:+y, 2:+z
        i + match dir {
            0 => 1,
            1 => gx,
            _ => gx * gy,
        }
    };
    let mut fx = vec![0.0f32; n];
    let mut fy = vec![0.0f32; n];
    let mut fz = vec![0.0f32; n];
    let ax = dy * dz;
    let ay = dx * dz;
    let az = dx * dy;
    for iz in 0..gz {
        for iy in 0..gy {
            for ix in 0..gx {
                let i = (iz * gy + iy) * gx + ix;
                if phase[i] != 3 {
                    continue;
                }
                if ix + 1 < gx {
                    let j = i + 1;
                    if phase[j] == 3 {
                        fx[i] = 0.5 * (ux[i] + ux[j]) * ax as f32;
                    }
                }
                if iy + 1 < gy {
                    let j = face(i, 1);
                    if phase[j] == 3 {
                        fy[i] = 0.5 * (uy[i] + uy[j]) * ay as f32;
                    }
                }
                if iz + 1 < gz {
                    let j = face(i, 2);
                    if phase[j] == 3 {
                        fz[i] = 0.5 * (uz[i] + uz[j]) * az as f32;
                    }
                }
            }
        }
    }
    let qin_per = (q_target / n_inlet_faces as f64) as f32;
    let mut qin = vec![0.0f32; n];
    let mut qout = vec![0.0f32; n];
    for iz in 0..gz {
        for iy in 0..gy {
            let i0 = (iz * gy + iy) * gx;
            if phase[i0] == 3 {
                qin[i0] = qin_per;
            }
            let i1 = (iz * gy + iy) * gx + (gx - 1);
            if phase[i1] == 3 {
                qout[i1] = (ux[i1] * (ax as f32)).max(0.0);
            }
        }
    }

    // Divergence and projection of fluid face fluxes
    let mut fid = vec![-1i32; n];
    let mut fg: Vec<i32> = Vec::with_capacity(n_fluid);
    for i in 0..n {
        if phase[i] == 3 {
            fid[i] = fg.len() as i32;
            fg.push(i as i32);
        }
    }
    let nf = fg.len();
    let rhs_l = vec![0.0f32; nf];
    let mut diag_l = vec![0.0f32; nf];
    let mut nb_l = vec![-1i32; 6 * nf];
    let mut coef_l = vec![0.0f32; 6 * nf];
    {
        // reset rhs_l via unsafe-free build
        let mut div = vec![0.0f64; nf];
        for (fi, &gi) in fg.iter().enumerate() {
            let i = gi as usize;
            let ix = i % gx;
            let iy = (i / gx) % gy;
            let iz = i / (gx * gy);
            let mut d = 0.0f64;
            // +x
            if ix + 1 < gx && phase[i + 1] == 3 {
                d += fx[i] as f64;
                let fj = fid[i + 1];
                let c = (dy * dz / dx) as f32;
                diag_l[fi] += c;
                coef_l[fi] -= c;
                nb_l[fi] = fj;
                diag_l[fj as usize] += c;
                coef_l[nf + fj as usize] -= c;
                nb_l[nf + fj as usize] = fi as i32;
            }
            // -x
            if ix > 0 && phase[i - 1] == 3 {
                d -= fx[i - 1] as f64;
            }
            // +y
            if iy + 1 < gy && phase[i + gx] == 3 {
                d += fy[i] as f64;
                let fj = fid[i + gx];
                let c = (dx * dz / dy) as f32;
                diag_l[fi] += c;
                coef_l[2 * nf + fi] -= c;
                nb_l[2 * nf + fi] = fj;
                diag_l[fj as usize] += c;
                coef_l[3 * nf + fj as usize] -= c;
                nb_l[3 * nf + fj as usize] = fi as i32;
            }
            if iy > 0 && phase[i - gx] == 3 {
                d -= fy[i - gx] as f64;
            }
            // +z
            if iz + 1 < gz && phase[i + gx * gy] == 3 {
                d += fz[i] as f64;
                let fj = fid[i + gx * gy];
                let c = (dx * dy / dz) as f32;
                diag_l[fi] += c;
                coef_l[4 * nf + fi] -= c;
                nb_l[4 * nf + fi] = fj;
                diag_l[fj as usize] += c;
                coef_l[5 * nf + fj as usize] -= c;
                nb_l[5 * nf + fj as usize] = fi as i32;
            }
            if iz > 0 && phase[i - gx * gy] == 3 {
                d -= fz[i - gx * gy] as f64;
            }
            if ix == 0 {
                d -= qin[i] as f64;
            }
            if ix == gx - 1 {
                d += qout[i] as f64;
                let c = (dy * dz / (0.5 * dx)) as f32;
                diag_l[fi] += c;
            }
            div[fi] = d;
        }
        let rhs_l: Vec<f32> = div.par_iter().map(|&d| (-d) as f32).collect();
        eprintln!("[cht] projecting fluid face fluxes (nf={nf})");
        let (phi, iters, rel) = pcg_solve(nf, &diag_l, &nb_l, &coef_l, &rhs_l, 1e-11, 6000);
        eprintln!("[cht] projection pcg iters={iters} residual={rel:.3e}");
        let ph = |i: usize| -> f64 { phi[fid[i] as usize] as f64 };
        for iz in 0..gz {
            for iy in 0..gy {
                for ix in 0..gx {
                    let i = (iz * gy + iy) * gx + ix;
                    if phase[i] != 3 {
                        continue;
                    }
                    if ix + 1 < gx && phase[i + 1] == 3 {
                        let c = dy * dz / dx;
                        fx[i] = (fx[i] as f64 + c * (ph(i) - ph(i + 1))) as f32;
                    }
                    if iy + 1 < gy && phase[i + gx] == 3 {
                        let c = dx * dz / dy;
                        fy[i] = (fy[i] as f64 + c * (ph(i) - ph(i + gx))) as f32;
                    }
                    if iz + 1 < gz && phase[i + gx * gy] == 3 {
                        let c = dx * dy / dz;
                        fz[i] = (fz[i] as f64 + c * (ph(i) - ph(i + gx * gy))) as f32;
                    }
                    if ix == gx - 1 {
                        let c = dy * dz / (0.5 * dx);
                        qout[i] = (qout[i] as f64 + c * ph(i)) as f32;
                    }
                }
            }
        }
    }
    // Enforce exact total outlet mass balance by a uniform tiny outlet-flux trim
    {
        let mut n_out_faces = 0usize;
        let mut qout_sum = 0.0f64;
        for iz in 0..gz {
            for iy in 0..gy {
                let i = (iz * gy + iy) * gx + (gx - 1);
                if phase[i] == 3 {
                    n_out_faces += 1;
                    qout_sum += qout[i] as f64;
                }
            }
        }
        if n_out_faces > 0 {
            let dq = (q_target - qout_sum) / n_out_faces as f64;
            for iz in 0..gz {
                for iy in 0..gy {
                    let i = (iz * gy + iy) * gx + (gx - 1);
                    if phase[i] == 3 {
                        qout[i] = (qout[i] as f64 + dq) as f32;
                    }
                }
            }
            eprintln!("[cht] outlet flux trim dq_per_face={:.3e} m3/s over {} faces", dq, n_out_faces);
        }
    }

    // Recompute divergence diagnostics
    let mut peak_div = 0.0f64;
    let mut sum_div = 0.0f64;
    let mut mass_out = 0.0f64;
    let mut mass_out_net = 0.0f64;
    let mut neg_out = 0usize;
    for &gi in &fg {
        let i = gi as usize;
        let ix = i % gx;
        let iy = (i / gx) % gy;
        let iz = i / (gx * gy);
        let mut d = 0.0f64;
        if ix + 1 < gx && phase[i + 1] == 3 {
            d += fx[i] as f64;
        }
        if ix > 0 && phase[i - 1] == 3 {
            d -= fx[i - 1] as f64;
        }
        if iy + 1 < gy && phase[i + gx] == 3 {
            d += fy[i] as f64;
        }
        if iy > 0 && phase[i - gx] == 3 {
            d -= fy[i - gx] as f64;
        }
        if iz + 1 < gz && phase[i + gx * gy] == 3 {
            d += fz[i] as f64;
        }
        if iz > 0 && phase[i - gx * gy] == 3 {
            d -= fz[i - gx * gy] as f64;
        }
        if ix == 0 {
            d -= qin[i] as f64;
        }
        if ix == gx - 1 {
            d += qout[i] as f64;
            mass_out += qout[i] as f64;
        }
        sum_div += d;
        if d.abs() > peak_div {
            peak_div = d.abs();
        }
    }
    let mass_in = q_target;
    eprintln!(
        "[cht] mass in={:.6e} m3/s, out={:.6e} m3/s, sum_div={:.3e}, peak cell divergence={:.3e} m3/s, neg_qout={}",
        mass_in, mass_out, sum_div, peak_div, neg_out
    );

    // Pad top cells
    let mut pad1_cells: Vec<i32> = Vec::new();
    let mut pad2_cells: Vec<i32> = Vec::new();
    let pad_sel =
        |x: f64, y: f64, p: &ChtPad| -> bool { x >= p.x0 && x <= p.x1 && y >= p.y0 && y <= p.y1 };
    for iz in 0..gz {
        for iy in 0..gy {
            for ix in 0..gx {
                let i = (iz * gy + iy) * gx + ix;
                if phase[i] != 2 {
                    continue;
                }
                if iz + 1 < gz {
                    let above = (iz + 1) * gy * gx + iy * gx + ix;
                    if phase[above] != 0 {
                        continue;
                    }
                }
                let x = origin[0] + (ix as f64 + 0.5) * dx;
                let y = origin[1] + (iy as f64 + 0.5) * dy;
                if pad_sel(x, y, &cfg.thermal.pad1) {
                    pad1_cells.push(idgrid[i]);
                } else if pad_sel(x, y, &cfg.thermal.pad2) {
                    pad2_cells.push(idgrid[i]);
                }
            }
        }
    }
    if pad1_cells.is_empty() || pad2_cells.is_empty() {
        return Err("pad top cell selection empty".to_string());
    }
    let face_area = dx * dy;
    let q_pad1 = cfg.thermal.pad1.power_w / (pad1_cells.len() as f64 * face_area);
    let q_pad2 = cfg.thermal.pad2.power_w / (pad2_cells.len() as f64 * face_area);
    eprintln!(
        "[cht] pad cells: pad1={} (area {:.6} m2, flux {:.1} W/m2), pad2={} (area {:.6} m2, flux {:.1} W/m2)",
        pad1_cells.len(),
        pad1_cells.len() as f64 * face_area,
        q_pad1,
        pad2_cells.len(),
        pad2_cells.len() as f64 * face_area,
        q_pad2
    );

    // Group active cells by (x,y) grid column sorted by z for line preconditioner
    let mut g_columns: Vec<Vec<i32>> = vec![Vec::new(); gx * gy];
    for (aid, &gi) in gidx.iter().enumerate() {
        let i = gi as usize;
        let ix = i % gx;
        let iy = (i / gx) % gy;
        g_columns[iy * gx + ix].push(aid as i32);
    }

    // Base matrix builder with contact conductance h (None = bonded)
    let build_matrix = |h_contact: Option<f64>| -> (Matrix, f64) {
        let mut diag = vec![0.0f32; na];
        let mut rhs = vec![0.0f32; na];
        let mut nb = vec![-1i32; 6 * na];
        let mut coef = vec![0.0f32; 6 * na];
        let mut contact_faces = 0usize;
        let kf = cfg.flow.k_fluid;
        let kb = cfg.solid.k_base;
        let kl = cfg.solid.k_lid;
        let cp = cfg.flow.cp;
        let rho = cfg.flow.rho;
        let add_cond = |diag: &mut [f32],
                        coef: &mut [f32],
                        nb: &mut [i32],
                        ai: usize,
                        aj: usize,
                        dir: usize,
                        c: f32| {
            if c == 0.0 {
                return;
            }
            diag[ai] += c;
            coef[dir * na + ai] -= c;
            nb[dir * na + ai] = aj as i32;
            diag[aj] += c;
            let opp = if dir % 2 == 0 { dir + 1 } else { dir - 1 };
            coef[opp * na + aj] -= c;
            nb[opp * na + aj] = ai as i32;
        };
        for ai in 0..na {
            let i = gidx[ai] as usize;
            let ix = i % gx;
            let iy = (i / gx) % gy;
            let iz = i / (gx * gy);
            let pi = phase[i];
            // +x face
            if ix + 1 < gx && phase[i + 1] != 0 {
                let j = i + 1;
                let pj = phase[j];
                let aj = idgrid[j] as usize;
                let c = if pi == 3 || pj == 3 {
                    let k1 = if pi == 3 {
                        kf
                    } else if pi == 1 {
                        kb
                    } else {
                        kl
                    };
                    let k2 = if pj == 3 {
                        kf
                    } else if pj == 1 {
                        kb
                    } else {
                        kl
                    };
                    let kh = if pi == pj {
                        k1
                    } else {
                        2.0 * k1 * k2 / (k1 + k2)
                    };
                    (dy * dz * kh / dx) as f32
                } else {
                    let k1 = if pi == 1 { kb } else { kl };
                    let k2 = if pj == 1 { kb } else { kl };
                    (dy * dz * k1 / dx) as f32
                };
                add_cond(&mut diag, &mut coef, &mut nb, ai, aj, 0, c);
                if pi == 3 && pj == 3 {
                    let f = rho * fx[i] as f64; // kg/s from i to j
                    if f > 0.0 {
                        diag[ai] += (cp * f) as f32;
                        coef[na + aj] -= (cp * f) as f32;
                        nb[na + aj] = ai as i32;
                    } else if f < 0.0 {
                        coef[ai] += (cp * f) as f32;
                        nb[ai] = aj as i32;
                        diag[aj] -= (cp * f) as f32;
                    }
                }
            }
            // +y face
            if iy + 1 < gy && phase[i + gx] != 0 {
                let j = i + gx;
                let pj = phase[j];
                let aj = idgrid[j] as usize;
                let c = if pi == 3 || pj == 3 {
                    let k1 = if pi == 3 {
                        kf
                    } else if pi == 1 {
                        kb
                    } else {
                        kl
                    };
                    let k2 = if pj == 3 {
                        kf
                    } else if pj == 1 {
                        kb
                    } else {
                        kl
                    };
                    let kh = if pi == pj {
                        k1
                    } else {
                        2.0 * k1 * k2 / (k1 + k2)
                    };
                    (dx * dz * kh / dy) as f32
                } else {
                    let k1 = if pi == 1 { kb } else { kl };
                    (dx * dz * k1 / dy) as f32
                };
                add_cond(&mut diag, &mut coef, &mut nb, ai, aj, 2, c);
                if pi == 3 && pj == 3 {
                    let f = rho * fy[i] as f64;
                    if f > 0.0 {
                        diag[ai] += (cp * f) as f32;
                        coef[2 * na + ai] -= 0.0; // handled below
                        coef[3 * na + aj] -= (cp * f) as f32;
                        nb[3 * na + aj] = ai as i32;
                    } else if f < 0.0 {
                        coef[2 * na + ai] += (cp * f) as f32;
                        nb[2 * na + ai] = aj as i32;
                        diag[aj] -= (cp * f) as f32;
                    }
                }
            }
            // +z face
            if iz + 1 < gz && phase[i + gx * gy] != 0 {
                let j = i + gx * gy;
                let pj = phase[j];
                let aj = idgrid[j] as usize;
                let is_contact = (pi == 1 && pj == 2) || (pi == 2 && pj == 1);
                let c = if is_contact {
                    contact_faces += 1;
                    let k1 = if pi == 1 { kb } else { kl };
                    let k2 = if pj == 1 { kb } else { kl };
                    let r = (dz / (2.0 * k1))
                        + (dz / (2.0 * k2))
                        + h_contact.map(|h| 1.0 / h).unwrap_or(0.0);
                    (dx * dy / r) as f32
                } else if pi == 3 || pj == 3 {
                    let k1 = if pi == 3 {
                        kf
                    } else if pi == 1 {
                        kb
                    } else {
                        kl
                    };
                    let k2 = if pj == 3 {
                        kf
                    } else if pj == 1 {
                        kb
                    } else {
                        kl
                    };
                    let kh = if pi == pj {
                        k1
                    } else {
                        2.0 * k1 * k2 / (k1 + k2)
                    };
                    (dx * dy * kh / dz) as f32
                } else {
                    let k1 = if pi == 1 { kb } else { kl };
                    let k2 = if pj == 1 { kb } else { kl };
                    (dx * dy * k1 / dz) as f32
                };
                add_cond(&mut diag, &mut coef, &mut nb, ai, aj, 4, c);
                if pi == 3 && pj == 3 {
                    let f = rho * fz[i] as f64;
                    if f > 0.0 {
                        diag[ai] += (cp * f) as f32;
                        coef[5 * na + aj] -= (cp * f) as f32;
                        nb[5 * na + aj] = ai as i32;
                    } else if f < 0.0 {
                        coef[4 * na + ai] += (cp * f) as f32;
                        nb[4 * na + ai] = aj as i32;
                        diag[aj] -= (cp * f) as f32;
                    }
                }
            }
            // outlet face advection
            if pi == 3 && ix == gx - 1 {
                let f = rho * qout[i] as f64;
                if f > 0.0 {
                    diag[ai] += (cp * f) as f32;
                }
            }
        }
        // pad energy sources
        let q1 = (q_pad1 * face_area) as f32;
        let q2 = (q_pad2 * face_area) as f32;
        for &a in &pad1_cells {
            rhs[a as usize] += q1;
        }
        for &a in &pad2_cells {
            rhs[a as usize] += q2;
        }
        // inlet Dirichlet in theta = T - T_inlet formulation (theta = 0)
        for iz in 0..gz {
            for iy in 0..gy {
                let i = (iz * gy + iy) * gx;
                if phase[i] == 3 {
                    let ai = idgrid[i] as usize;
                    diag[ai] = 1.0;
                    rhs[ai] = 0.0;
                    for d in 0..6 {
                        coef[d * na + ai] = 0.0;
                    }
                }
            }
        }
        (
            Matrix {
                na,
                diag,
                rhs,
                nb,
                coef,
            },
            contact_faces as f64 * face_area,
        )
    };

    let out_dir = PathBuf::from(out_override.unwrap_or(&cfg.output.out_dir));
    fs::create_dir_all(&out_dir)
        .map_err(|e| format!("cannot create {}: {e}", out_dir.display()))?;

    let tin = cfg.thermal.t_inlet_c as f32;
    let q_total = cfg.thermal.pad1.power_w + cfg.thermal.pad2.power_w;

    let cases: Vec<(String, Option<f64>, bool)> = if let Some(list) = &cfg.thermal.contact_sweep {
        list.iter()
            .map(|s| {
                if s.eq_ignore_ascii_case("bonded") {
                    ("bonded".to_string(), None, true)
                } else {
                    let v: f64 = s.parse().unwrap_or(0.0);
                    (s.clone(), Some(v), false)
                }
            })
            .collect()
    } else if cfg.thermal.bonded {
        vec![("bonded".to_string(), None, true)]
    } else {
        let h = cfg.thermal.contact_conductance_w_m2k.unwrap_or(2000.0);
        vec![(format!("{h}"), Some(h), false)]
    };

    let mut summaries: Vec<ChtSummary> = Vec::new();
    let mut t_prev = vec![0.0f32; na];
    let mut last_matrix: Option<Matrix> = None;

    for (ci, (label, h_opt, bonded)) in cases.iter().enumerate() {
        let (m, contact_area) = build_matrix(*h_opt);
        eprintln!(
            "[cht] solving case {}/{} h={:?} bonded={} contact_area={:.6} m2",
            ci + 1,
            cases.len(),
            h_opt,
            bonded,
            contact_area
        );
        {
            let mut dmin = f32::INFINITY;
            let mut dmax = 0.0f32;
            let mut cmin = 0.0f32;
            let mut cmax = 0.0f32;
            let mut zero_diag = 0usize;
            let mut pos_off = 0usize;
            for i in 0..na {
                let di = m.diag[i];
                if di < dmin { dmin = di; }
                if di > dmax { dmax = di; }
                if di <= 0.0 { zero_diag += 1; }
                for d in 0..6 {
                    let c = m.coef[d * na + i];
                    if m.nb[d * na + i] >= 0 {
                        if c < cmin { cmin = c; }
                        if c > cmax { cmax = c; }
                        if c > 0.0 { pos_off += 1; }
                    }
                }
            }
            eprintln!("[cht] matrix diag [{dmin:.3e}, {dmax:.3e}] zero_diag={zero_diag} offdiag [{cmin:.3e}, {cmax:.3e}] positive_offdiag={pos_off}");
        }
        let t_solve = std::time::Instant::now();
        let (iters, rel) = gmres_solve(&m, &g_columns, &mut t_prev, 5e-4, 40, 3000);
        eprintln!("[cht] gmres iters={iters} residual={rel:.3e} time_s={:.1}", t_solve.elapsed().as_secs_f64());
        // Diagnostics from model state (theta + T_inlet)
        let t_abs: Vec<f32> = t_prev.iter().map(|&v| v + tin).collect();
        let t = &t_abs;
        let pad1 = stats_for_cells(t, &pad1_cells, face_area);
        let pad2 = stats_for_cells(t, &pad2_cells, face_area);
        let mut t_max_overall = f64::NEG_INFINITY;
        for &v in t.iter() {
            if (v as f64) > t_max_overall {
                t_max_overall = v as f64;
            }
        }
        // Outlet temperature and energy balance
        let mut q_out_vol = 0.0f64;
        let mut q_out_t = 0.0f64;
        for &gi in &fg {
            let i = gi as usize;
            if i % gx == gx - 1 {
                let qo = qout[i] as f64;
                if qo > 0.0 {
                    q_out_vol += qo;
                    q_out_t += qo * t[idgrid[i] as usize] as f64;
                }
            }
        }
        let t_out_mass = if q_out_vol > 0.0 {
            q_out_t / q_out_vol
        } else {
            cfg.thermal.t_inlet_c
        };
        let delta_t_fluid = t_out_mass - cfg.thermal.t_inlet_c;
        let q_out_w = cfg.flow.rho * cfg.flow.cp * delta_t_fluid * q_out_vol;
        let energy_err = (q_out_w - q_total) / q_total * 100.0;
        let mass_out_kg_s = cfg.flow.rho * q_out_vol;
        let mass_err = (mass_out_kg_s - cfg.flow.mass_flow_kg_s) / cfg.flow.mass_flow_kg_s * 100.0;
        let r_th = (pad1.t_max_c - cfg.thermal.t_inlet_c) / q_total;
        summaries.push(ChtSummary {
            id: cfg.id.clone(),
            tag: if cfg.output.tag.is_empty() {
                label.clone()
            } else {
                cfg.output.tag.clone()
            },
            grid: [gx as u32, gy as u32, gz as u32],
            active_cells: na,
            fluid_cells: n_fluid,
            base_cells: n_base,
            lid_cells: n_lid,
            contact_area_m2: contact_area,
            contact_conductance_w_m2k: *h_opt,
            bonded: *bonded,
            pad1,
            pad2,
            t_max_overall_c: t_max_overall,
            t_out_mass_c: t_out_mass,
            delta_t_fluid_c: delta_t_fluid,
            q_in_w: q_total,
            q_out_w,
            energy_balance_error_pct: energy_err,
            mass_flow_target_kg_s: cfg.flow.mass_flow_kg_s,
            mass_flow_out_kg_s: mass_out_kg_s,
            mass_balance_error_pct: mass_err,
            peak_face_divergence_m3_s: peak_div,
            solver_iters: iters,
            solver_residual: rel,
            r_th_c_per_w: r_th,
            velocity_scale_m_s: velocity_scale,
            mean_inlet_u_lu,
        });
        let save_this = cfg.output.save_field
            && (cases.len() == 1 || (h_opt == &Some(2000.0) && label == "2000"));
        if save_this {
            let mut field = vec![0.0f32; n];
            for (ai, &gi) in gidx.iter().enumerate() {
                field[gi as usize] = t_abs[ai];
            }
            let fname = if cases.len() == 1 {
                if cfg.output.tag.is_empty() { "temperature.bin".to_string() } else { format!("temperature_{}.bin", cfg.output.tag) }
            } else if cfg.output.tag.is_empty() {
                "temperature_h2000.bin".to_string()
            } else {
                format!("temperature_{}_h2000.bin", cfg.output.tag)
            };
            let bytes: Vec<u8> = field.iter().flat_map(|v| v.to_le_bytes()).collect();
            fs::write(out_dir.join(&fname), bytes).map_err(|e| e.to_string())?;
        }
        last_matrix = Some(m);
    }
    drop(last_matrix);

    let json = serde_json::to_string_pretty(&summaries).map_err(|e| e.to_string())?;
    let fname = if cases.len() > 1 {
        "sweep_results.json"
    } else {
        "summary.json"
    };
    fs::write(out_dir.join(fname), format!("{json}\n")).map_err(|e| e.to_string())?;
    eprintln!("[cht] wrote {}", out_dir.join(fname).display());
    Ok(())
}
