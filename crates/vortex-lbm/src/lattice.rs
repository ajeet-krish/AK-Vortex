pub const NUM_DIRS: usize = 9;

pub const CX: [i32; 9] = [0, 1, 0, -1, 0, 1, -1, -1, 1];
pub const CY: [i32; 9] = [0, 0, 1, 0, -1, 1, 1, -1, -1];

pub const WEIGHTS: [f32; 9] = [
    4.0 / 9.0,
    1.0 / 9.0,
    1.0 / 9.0,
    1.0 / 9.0,
    1.0 / 9.0,
    1.0 / 36.0,
    1.0 / 36.0,
    1.0 / 36.0,
    1.0 / 36.0,
];

pub const OPPOSITE: [usize; 9] = [0, 3, 4, 1, 2, 7, 8, 5, 6];

#[derive(Debug, Clone, Copy)]
pub struct MrtParams {
    pub s_shear: f32,
    pub s_bulk: f32,
    pub s_normal: f32,
}

impl MrtParams {
    pub fn from_tau(tau: f32) -> Self {
        let s = (1.0 / tau.max(0.501)).clamp(0.5, 1.99);
        Self {
            s_shear: s,
            s_bulk: 1.2,
            s_normal: 1.0,
        }
    }
}

#[inline]
pub fn feq(i: usize, rho: f32, ux: f32, uy: f32) -> f32 {
    let cx = CX[i] as f32;
    let cy = CY[i] as f32;
    let cu = cx * ux + cy * uy;
    let uu = ux * ux + uy * uy;
    WEIGHTS[i] * rho * (1.0 + 3.0 * cu + 4.5 * cu * cu - 1.5 * uu)
}
