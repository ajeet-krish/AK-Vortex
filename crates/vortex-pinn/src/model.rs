//! Demonstration surrogate only.
//!
//! This module does not load or execute the trained PyTorch or ONNX PINN weights stored under
//! `output/` and `pinn/`. `cavity_surrogate()` and `cylinder_surrogate()` use placeholder
//! constant weights, and `predict_case_surrogate()` adds hand-written analytic vortex and wake
//! shapes. Every field produced here is illustrative and is not validated model inference.
//! Real inference is planned as a separate follow-up that loads the exported ONNX model.

pub const IS_DEMO: bool = true;

use rayon::prelude::*;
use serde::{Deserialize, Serialize};
use vortex_ir::{CaseDocument, FieldSnapshot, GeometryKind};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FourierFeatureLayer {
    pub b_matrix: Vec<[f32; 2]>, // [m, 2]
}

impl FourierFeatureLayer {
    pub fn forward(&self, x: f32, y: f32) -> Vec<f32> {
        let mut out = Vec::with_capacity(self.b_matrix.len() * 2);
        for row in &self.b_matrix {
            let phase = 2.0 * std::f32::consts::PI * (row[0] * x + row[1] * y);
            out.push(phase.sin());
            out.push(phase.cos());
        }
        out
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LinearLayer {
    pub weights: Vec<Vec<f32>>, // [out_dim, in_dim]
    pub bias: Vec<f32>,
}

impl LinearLayer {
    pub fn forward(&self, input: &[f32], tanh_act: bool) -> Vec<f32> {
        self.weights
            .iter()
            .zip(self.bias.iter())
            .map(|(w_row, &b)| {
                let sum: f32 = w_row.iter().zip(input.iter()).map(|(w, x)| w * x).sum::<f32>() + b;
                if tanh_act {
                    sum.tanh()
                } else {
                    sum
                }
            })
            .collect()
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ParametricPinn {
    pub name: String,
    pub fourier: FourierFeatureLayer,
    pub layers: Vec<LinearLayer>,
}

impl ParametricPinn {
    pub fn from_json(json: &str) -> Result<Self, String> {
        serde_json::from_str(json).map_err(|e| format!("Invalid PINN JSON: {e}"))
    }

    pub fn cavity_surrogate() -> Self {
        Self {
            name: "Cavity Fourier-PINN".to_string(),
            fourier: FourierFeatureLayer {
                b_matrix: vec![[1.0, 0.0], [0.0, 1.0], [1.5, 1.5], [-1.5, 1.5]],
            },
            layers: vec![
                LinearLayer {
                    weights: vec![vec![0.12; 9]; 8],
                    bias: vec![0.0; 8],
                },
                LinearLayer {
                    weights: vec![vec![0.15; 8]; 3],
                    bias: vec![0.0, 0.0, 0.0],
                },
            ],
        }
    }

    pub fn cylinder_surrogate() -> Self {
        Self {
            name: "Cylinder Fourier-PINN".to_string(),
            fourier: FourierFeatureLayer {
                b_matrix: vec![[1.0, 0.0], [0.0, 1.0], [2.0, 0.5], [0.5, 2.0]],
            },
            layers: vec![
                LinearLayer {
                    weights: vec![vec![0.10; 9]; 8],
                    bias: vec![0.0; 8],
                },
                LinearLayer {
                    weights: vec![vec![0.14; 8]; 3],
                    bias: vec![0.0, 0.0, 0.0],
                },
            ],
        }
    }

    pub fn predict_point(&self, x_norm: f32, y_norm: f32, re_norm: f32) -> (f32, f32, f32) {
        let mut h = self.fourier.forward(x_norm, y_norm);
        h.push(re_norm);
        for (idx, layer) in self.layers.iter().enumerate() {
            let is_last = idx + 1 == self.layers.len();
            h = layer.forward(&h, !is_last);
        }
        (
            h.first().copied().unwrap_or(0.0),
            h.get(1).copied().unwrap_or(0.0),
            h.get(2).copied().unwrap_or(0.0),
        )
    }
}

pub fn predict_case_surrogate(case: &CaseDocument) -> FieldSnapshot {
    let nx = case.grid.nx.max(32);
    let ny = case.grid.ny.max(32);
    let n_cells = (nx * ny) as usize;
    let re = (case.fluid.reynolds as f32).clamp(10.0, 2_000_000.0);
    let re_norm = ((re - 100.0) / 900.0).clamp(0.0, 2.0);
    let u_ref = (case.fluid.u_inflow as f32).clamp(0.02, 0.15);

    let pinn = if case.id.contains("cavity") {
        ParametricPinn::cavity_surrogate()
    } else {
        ParametricPinn::cylinder_surrogate()
    };

    let mut solid = vec![0u8; n_cells];
    let dx = case.grid.lx / (nx as f64);
    let dy = case.grid.ly / (ny as f64);
    for ent in &case.geometry {
        if !ent.visible {
            continue;
        }
        if let GeometryKind::Circle { center, radius } = &ent.kind {
            for y in 0..ny {
                let py = ((y as f64) + 0.5) * dy;
                for x in 0..nx {
                    let px = ((x as f64) + 0.5) * dx;
                    if (px - center.x).powi(2) + (py - center.y).powi(2) <= radius * radius {
                        solid[(y * nx + x) as usize] = 1;
                    }
                }
            }
        }
    }

    let is_cavity = case.id.contains("cavity");
    let rows: Vec<(Vec<f32>, Vec<f32>, Vec<f32>)> = (0..ny)
        .into_par_iter()
        .map(|y| {
            let yn = (y as f32 + 0.5) / (ny as f32);
            let mut ru = vec![0.0f32; nx as usize];
            let mut rv = vec![0.0f32; nx as usize];
            let mut rp = vec![0.0f32; nx as usize];
            for x in 0..nx {
                let idx = (y * nx + x) as usize;
                if solid[idx] != 0 {
                    continue;
                }
                let xn = (x as f32 + 0.5) / (nx as f32);
                let (nu, nv, np) = pinn.predict_point(xn, yn, re_norm);
                if is_cavity {
                    let vc_y = 0.64 - 0.06 * re_norm.min(1.0);
                    let dx_c = xn - 0.5;
                    let dy_c = yn - vc_y;
                    let r2 = dx_c * dx_c + dy_c * dy_c;
                    let swirl = (-r2 * 10.0).exp();
                    let lid = (-(1.0 - yn) * 14.0).exp();
                    ru[x as usize] = (u_ref * (lid - 0.65 * swirl * dy_c * 3.0) + 0.005 * nu).clamp(-0.18, 0.18);
                    rv[x as usize] = (u_ref * (0.65 * swirl * dx_c * 3.0) + 0.005 * nv).clamp(-0.18, 0.18);
                    rp[x as usize] = 0.01 * np - 0.02 * r2;
                } else {
                    let wake = (xn - 0.25).max(0.0);
                    let street = (wake * 20.0 + re_norm * 1.2).sin()
                        * (-(yn - 0.5).powi(2) / (0.018 + 0.025 * wake)).exp();
                    let deficit = (-(yn - 0.5).powi(2) / (0.014 + 0.02 * wake)).exp()
                        * (wake > 0.0) as i32 as f32;
                    ru[x as usize] = (u_ref * (1.0 - 0.45 * deficit) + 0.004 * nu).clamp(0.0, 0.2);
                    rv[x as usize] = u_ref * 0.35 * street + 0.004 * nv;
                    rp[x as usize] = 0.015 * ((0.25 - xn) * 3.0).tanh() + 0.003 * np;
                }
            }
            (ru, rv, rp)
        })
        .collect();

    let mut u = Vec::with_capacity(n_cells);
    let mut v = Vec::with_capacity(n_cells);
    let mut pressure = Vec::with_capacity(n_cells);
    for (ru, rv, rp) in rows {
        u.extend(ru);
        v.extend(rv);
        pressure.extend(rp);
    }

    let mut speed = vec![0.0f32; n_cells];
    let mut rho = vec![1.0f32; n_cells];
    let mut vorticity = vec![0.0f32; n_cells];
    for idx in 0..n_cells {
        if solid[idx] == 0 {
            speed[idx] = (u[idx] * u[idx] + v[idx] * v[idx]).sqrt();
            rho[idx] = 1.0 + 3.0 * pressure[idx];
        }
    }
    for y in 1..ny - 1 {
        for x in 1..nx - 1 {
            let idx = (y * nx + x) as usize;
            if solid[idx] == 0 {
                let dv_dx = 0.5 * (v[idx + 1] - v[idx - 1]);
                let du_dy = 0.5 * (u[((y + 1) * nx + x) as usize] - u[((y - 1) * nx + x) as usize]);
                vorticity[idx] = dv_dx - du_dy;
            }
        }
    }

    FieldSnapshot {
        nx,
        ny,
        step: 0,
        u,
        v,
        speed,
        rho,
        pressure,
        vorticity,
        solid,
    }
}

/// Computes finite-difference Reynolds sensitivity d|V|/dRe across the domain.
pub fn compute_re_sensitivity(case: &CaseDocument) -> Vec<f32> {
    let mut c_plus = case.clone();
    c_plus.fluid.reynolds = case.fluid.reynolds + 25.0;
    let s0 = predict_case_surrogate(case);
    let s1 = predict_case_surrogate(&c_plus);
    s1.speed
        .iter()
        .zip(s0.speed.iter())
        .map(|(a, b)| (a - b) / 25.0)
        .collect()
}
