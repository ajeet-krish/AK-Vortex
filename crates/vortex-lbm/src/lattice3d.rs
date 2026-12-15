pub const NUM_DIRS_3D: usize = 19;

pub const CX3: [i32; 19] = [
    0, 1, -1, 0, 0, 0, 0, 1, -1, 1, -1, 1, -1, 1, -1, 0, 0, 0, 0,
];

pub const CY3: [i32; 19] = [
    0, 0, 0, 1, -1, 0, 0, 1, -1, -1, 1, 0, 0, 0, 0, 1, -1, 1, -1,
];

pub const CZ3: [i32; 19] = [
    0, 0, 0, 0, 0, 1, -1, 0, 0, 0, 0, 1, -1, -1, 1, 1, -1, -1, 1,
];

pub const WEIGHTS3: [f32; 19] = [
    1.0 / 3.0,
    1.0 / 18.0,
    1.0 / 18.0,
    1.0 / 18.0,
    1.0 / 18.0,
    1.0 / 18.0,
    1.0 / 18.0,
    1.0 / 36.0,
    1.0 / 36.0,
    1.0 / 36.0,
    1.0 / 36.0,
    1.0 / 36.0,
    1.0 / 36.0,
    1.0 / 36.0,
    1.0 / 36.0,
    1.0 / 36.0,
    1.0 / 36.0,
    1.0 / 36.0,
    1.0 / 36.0,
];

pub const OPPOSITE3: [usize; 19] = [
    0, 2, 1, 4, 3, 6, 5, 8, 7, 10, 9, 12, 11, 14, 13, 16, 15, 18, 17,
];

/// Specular reflection across y-normal walls (cy -> -cy).
pub const REFLECT_Y3: [usize; 19] = [
    0, 1, 2, 4, 3, 5, 6, 9, 10, 7, 8, 11, 12, 13, 14, 18, 17, 16, 15,
];

/// Specular reflection across z-normal walls (cz -> -cz).
pub const REFLECT_Z3: [usize; 19] = [
    0, 1, 2, 3, 4, 6, 5, 7, 8, 9, 10, 13, 14, 11, 12, 17, 18, 15, 16,
];

#[inline]
pub fn feq3d(i: usize, rho: f32, ux: f32, uy: f32, uz: f32) -> f32 {
    let cx = CX3[i] as f32;
    let cy = CY3[i] as f32;
    let cz = CZ3[i] as f32;
    let cu = cx * ux + cy * uy + cz * uz;
    let uu = ux * ux + uy * uy + uz * uz;
    WEIGHTS3[i] * rho * (1.0 + 3.0 * cu + 4.5 * cu * cu - 1.5 * uu)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn d3q19_weights_and_opposites_valid() {
        let sum: f32 = WEIGHTS3.iter().sum();
        assert!((sum - 1.0).abs() < 1e-6, "weights sum = {sum}");

        for i in 0..NUM_DIRS_3D {
            let opp = OPPOSITE3[i];
            assert_eq!(OPPOSITE3[opp], i);
            assert_eq!(CX3[opp], -CX3[i]);
            assert_eq!(CY3[opp], -CY3[i]);
            assert_eq!(CZ3[opp], -CZ3[i]);

            let ry = REFLECT_Y3[i];
            assert_eq!(CX3[ry], CX3[i]);
            assert_eq!(CY3[ry], -CY3[i]);
            assert_eq!(CZ3[ry], CZ3[i]);

            let rz = REFLECT_Z3[i];
            assert_eq!(CX3[rz], CX3[i]);
            assert_eq!(CY3[rz], CY3[i]);
            assert_eq!(CZ3[rz], -CZ3[i]);
        }

        let rho = 1.05;
        let (ux, uy, uz) = (0.04, -0.02, 0.03);
        let mut r = 0.0;
        let (mut mx, mut my, mut mz) = (0.0, 0.0, 0.0);
        for i in 0..NUM_DIRS_3D {
            let f = feq3d(i, rho, ux, uy, uz);
            r += f;
            mx += f * CX3[i] as f32;
            my += f * CY3[i] as f32;
            mz += f * CZ3[i] as f32;
        }
        assert!((r - rho).abs() < 1e-5);
        assert!((mx / r - ux).abs() < 1e-5);
        assert!((my / r - uy).abs() < 1e-5);
        assert!((mz / r - uz).abs() < 1e-5);
    }
}
