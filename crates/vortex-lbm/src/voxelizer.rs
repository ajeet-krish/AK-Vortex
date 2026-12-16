use rayon::prelude::*;
use vortex_ir::Point3;

#[derive(Clone, Copy)]
struct TriBboxYZ {
    y_min: f64,
    y_max: f64,
    z_min: f64,
    z_max: f64,
    tri: [Point3; 3],
}

/// Ray-cast parity voxelizer along +X for watertight closed triangle meshes.
pub fn voxelize_stl_triangles(
    triangles: &[[Point3; 3]],
    nx: u32,
    ny: u32,
    nz: u32,
    lx: f64,
    ly: f64,
    lz: f64,
    solid_mask: &mut [u8],
) -> usize {
    if triangles.is_empty() || nx == 0 || ny == 0 || nz == 0 {
        return 0;
    }

    let dx = lx / (nx as f64);
    let dy = ly / (ny as f64);
    let dz = lz / (nz as f64);

    let tri_boxes: Vec<TriBboxYZ> = triangles
        .iter()
        .map(|&tri| TriBboxYZ {
            y_min: tri[0].y.min(tri[1].y).min(tri[2].y),
            y_max: tri[0].y.max(tri[1].y).max(tri[2].y),
            z_min: tri[0].z.min(tri[1].z).min(tri[2].z),
            z_max: tri[0].z.max(tri[1].z).max(tri[2].z),
            tri,
        })
        .collect();

    let nx_u = nx as usize;
    let ny_u = ny as usize;
    let nz_u = nz as usize;

    const BINS_YZ: usize = 64;
    let mut yz_bins = vec![Vec::<usize>::new(); BINS_YZ * BINS_YZ];
    for (ti, tb) in tri_boxes.iter().enumerate() {
        let y0 = ((tb.y_min / ly) * (BINS_YZ as f64)).floor() as isize;
        let y1 = ((tb.y_max / ly) * (BINS_YZ as f64)).floor() as isize;
        let z0 = ((tb.z_min / lz) * (BINS_YZ as f64)).floor() as isize;
        let z1 = ((tb.z_max / lz) * (BINS_YZ as f64)).floor() as isize;
        if y1 < 0 || y0 >= BINS_YZ as isize || z1 < 0 || z0 >= BINS_YZ as isize {
            continue;
        }
        let by0 = y0.clamp(0, (BINS_YZ - 1) as isize) as usize;
        let by1 = y1.clamp(0, (BINS_YZ - 1) as isize) as usize;
        let bz0 = z0.clamp(0, (BINS_YZ - 1) as isize) as usize;
        let bz1 = z1.clamp(0, (BINS_YZ - 1) as isize) as usize;
        for bz in bz0..=bz1 {
            for by in by0..=by1 {
                yz_bins[bz * BINS_YZ + by].push(ti);
            }
        }
    }

    let row_hits: Vec<Vec<usize>> = (0..(ny_u * nz_u))
        .into_par_iter()
        .map(|yz| {
            let z = yz / ny_u;
            let y = yz % ny_u;
            // Tiny deterministic offset avoids ray hits on shared triangle edges/vertices.
            let py = ((y as f64) + 0.5) * dy + 1.13e-9;
            let pz = ((z as f64) + 0.5) * dz + 1.37e-9;

            let by = (((py / ly) * (BINS_YZ as f64)).floor() as isize)
                .clamp(0, (BINS_YZ - 1) as isize) as usize;
            let bz = (((pz / lz) * (BINS_YZ as f64)).floor() as isize)
                .clamp(0, (BINS_YZ - 1) as isize) as usize;

            let mut hits = Vec::<f64>::new();
            for &ti in &yz_bins[bz * BINS_YZ + by] {
                let tb = &tri_boxes[ti];
                if py < tb.y_min || py > tb.y_max || pz < tb.z_min || pz > tb.z_max {
                    continue;
                }
                let [a, b, c] = tb.tri;
                let denom = (b.y - c.y) * (a.z - c.z) + (c.z - b.z) * (a.y - c.y);
                if denom.abs() < 1e-18 {
                    continue;
                }
                let w0 = ((b.y - c.y) * (pz - c.z) + (c.z - b.z) * (py - c.y)) / denom;
                let w1 = ((c.y - a.y) * (pz - c.z) + (a.z - c.z) * (py - c.y)) / denom;
                let w2 = 1.0 - w0 - w1;
                if w0 >= 0.0 && w1 >= 0.0 && w2 >= 0.0 {
                    let x_hit = w0 * a.x + w1 * b.x + w2 * c.x;
                    hits.push(x_hit);
                }
            }

            if hits.is_empty() {
                return Vec::new();
            }
            hits.sort_by(|u, v| u.partial_cmp(v).unwrap_or(std::cmp::Ordering::Equal));

            let mut solid_xs = Vec::new();
            for x in 0..nx_u {
                let px = ((x as f64) + 0.5) * dx;
                let crossings = hits.partition_point(|&h| h < px);
                if crossings % 2 == 1 {
                    solid_xs.push(x);
                }
            }
            solid_xs
        })
        .collect();

    let mut newly_marked = 0usize;
    for (yz, xs) in row_hits.into_iter().enumerate() {
        let row_offset = yz * nx_u;
        for x in xs {
            let idx = row_offset + x;
            if solid_mask[idx] == 0 {
                solid_mask[idx] = 1;
                newly_marked += 1;
            }
        }
    }
    newly_marked
}

/// Computes characteristic length (in cells) and frontal projected area (in cells^2)
/// normal to +X flow from a voxelized solid mask.
pub fn compute_mask_metrics(solid_mask: &[u8], nx: u32, ny: u32, nz: u32) -> (f32, f32) {
    let nx_u = nx as usize;
    let ny_u = ny as usize;
    let nz_u = nz as usize;

    let mut min_x = nx_u;
    let mut max_x = 0usize;
    let mut min_y = ny_u;
    let mut max_y = 0usize;
    let mut frontal_area = 0usize;

    for z in 0..nz_u {
        for y in 0..ny_u {
            let mut col_hit = false;
            let row = (z * ny_u + y) * nx_u;
            for x in 0..nx_u {
                if solid_mask[row + x] != 0 {
                    col_hit = true;
                    min_x = min_x.min(x);
                    max_x = max_x.max(x);
                    min_y = min_y.min(y);
                    max_y = max_y.max(y);
                }
            }
            if col_hit {
                frontal_area += 1;
            }
        }
    }

    if frontal_area == 0 {
        return ((ny as f32) * 0.25, ((ny as f32) * (nz as f32) * 0.1).max(1.0));
    }

    let x_span = (max_x.saturating_sub(min_x) + 1) as f32;
    let y_span = (max_y.saturating_sub(min_y) + 1) as f32;
    let char_len = x_span.max(y_span).max(4.0);
    (char_len, (frontal_area as f32).max(1.0))
}

#[derive(Clone, Copy)]
struct TriBbox3D {
    min_x: f64,
    max_x: f64,
    min_y: f64,
    max_y: f64,
    min_z: f64,
    max_z: f64,
    tri: [Point3; 3],
}

#[inline]
fn ray_triangle_t(
    ox: f64,
    oy: f64,
    oz: f64,
    dx: f64,
    dy: f64,
    dz: f64,
    tri: &[Point3; 3],
) -> Option<f64> {
    let [v0, v1, v2] = *tri;
    let e1x = v1.x - v0.x;
    let e1y = v1.y - v0.y;
    let e1z = v1.z - v0.z;
    let e2x = v2.x - v0.x;
    let e2y = v2.y - v0.y;
    let e2z = v2.z - v0.z;

    let hx = dy * e2z - dz * e2y;
    let hy = dz * e2x - dx * e2z;
    let hz = dx * e2y - dy * e2x;
    let a = e1x * hx + e1y * hy + e1z * hz;
    if a.abs() < 1e-12 {
        return None;
    }
    let f = 1.0 / a;
    let sx = ox - v0.x;
    let sy = oy - v0.y;
    let sz = oz - v0.z;
    let u = f * (sx * hx + sy * hy + sz * hz);
    if !(0.0..=1.0).contains(&u) {
        return None;
    }
    let qx = sy * e1z - sz * e1y;
    let qy = sz * e1x - sx * e1z;
    let qz = sx * e1y - sy * e1x;
    let v = f * (dx * qx + dy * qy + dz * qz);
    if v < 0.0 || u + v > 1.0 {
        return None;
    }
    let t = f * (e2x * qx + e2y * qy + e2z * qz);
    if t >= 0.0 {
        Some(t)
    } else {
        None
    }
}

/// Computes sub-grid Bouzidi wall distance fractions `q in [0.02, 0.98]` (SoA `19 * n_cells`)
/// for every fluid-to-solid boundary link using Moller-Trumbore ray-triangle intersections.
pub fn compute_bouzidi_q(
    triangles: &[[Point3; 3]],
    solid_mask: &[u8],
    nx: u32,
    ny: u32,
    nz: u32,
    lx: f64,
    ly: f64,
    lz: f64,
) -> Vec<f32> {
    use crate::lattice3d::{CX3, CY3, CZ3, NUM_DIRS_3D};

    let nx_u = nx as usize;
    let ny_u = ny as usize;
    let nz_u = nz as usize;
    let n_cells = nx_u * ny_u * nz_u;
    let mut q_arr = vec![-1.0f32; NUM_DIRS_3D * n_cells];
    if triangles.is_empty() {
        return q_arr;
    }

    let dx = lx / (nx as f64);
    let dy = ly / (ny as f64);
    let dz = lz / (nz as f64);

    let boxes: Vec<TriBbox3D> = triangles
        .iter()
        .map(|&tri| TriBbox3D {
            min_x: tri[0].x.min(tri[1].x).min(tri[2].x),
            max_x: tri[0].x.max(tri[1].x).max(tri[2].x),
            min_y: tri[0].y.min(tri[1].y).min(tri[2].y),
            max_y: tri[0].y.max(tri[1].y).max(tri[2].y),
            min_z: tri[0].z.min(tri[1].z).min(tri[2].z),
            max_z: tri[0].z.max(tri[1].z).max(tri[2].z),
            tri,
        })
        .collect();

    const BINS_3D: usize = 32;
    let mut bins_3d = vec![Vec::<usize>::new(); BINS_3D * BINS_3D * BINS_3D];
    let pad_x = dx + 1e-5;
    let pad_y = dy + 1e-5;
    let pad_z = dz + 1e-5;
    for (ti, tb) in boxes.iter().enumerate() {
        let x0 = (((tb.min_x - pad_x) / lx) * (BINS_3D as f64)).floor() as isize;
        let x1 = (((tb.max_x + pad_x) / lx) * (BINS_3D as f64)).floor() as isize;
        let y0 = (((tb.min_y - pad_y) / ly) * (BINS_3D as f64)).floor() as isize;
        let y1 = (((tb.max_y + pad_y) / ly) * (BINS_3D as f64)).floor() as isize;
        let z0 = (((tb.min_z - pad_z) / lz) * (BINS_3D as f64)).floor() as isize;
        let z1 = (((tb.max_z + pad_z) / lz) * (BINS_3D as f64)).floor() as isize;
        if x1 < 0
            || x0 >= BINS_3D as isize
            || y1 < 0
            || y0 >= BINS_3D as isize
            || z1 < 0
            || z0 >= BINS_3D as isize
        {
            continue;
        }
        let bx0 = x0.clamp(0, (BINS_3D - 1) as isize) as usize;
        let bx1 = x1.clamp(0, (BINS_3D - 1) as isize) as usize;
        let by0 = y0.clamp(0, (BINS_3D - 1) as isize) as usize;
        let by1 = y1.clamp(0, (BINS_3D - 1) as isize) as usize;
        let bz0 = z0.clamp(0, (BINS_3D - 1) as isize) as usize;
        let bz1 = z1.clamp(0, (BINS_3D - 1) as isize) as usize;
        for bz in bz0..=bz1 {
            for by in by0..=by1 {
                for bx in bx0..=bx1 {
                    bins_3d[(bz * BINS_3D + by) * BINS_3D + bx].push(ti);
                }
            }
        }
    }

    // Collect only boundary fluid cells that neighbor at least one solid cell
    let boundary_cells: Vec<(usize, usize, usize, usize)> = (0..n_cells)
        .into_par_iter()
        .filter_map(|idx| {
            if solid_mask[idx] != 0 {
                return None;
            }
            let z = idx / (nx_u * ny_u);
            let rem = idx % (nx_u * ny_u);
            let y = rem / nx_u;
            let x = rem % nx_u;
            for i in 1..NUM_DIRS_3D {
                let sx = x as i32 - CX3[i];
                let sy = y as i32 - CY3[i];
                let sz = z as i32 - CZ3[i];
                if sx >= 0
                    && sx < nx as i32
                    && sy >= 0
                    && sy < ny as i32
                    && sz >= 0
                    && sz < nz as i32
                {
                    let sidx = ((sz as usize) * ny_u + (sy as usize)) * nx_u + (sx as usize);
                    if solid_mask[sidx] != 0 {
                        return Some((idx, x, y, z));
                    }
                }
            }
            None
        })
        .collect();

    let cell_results: Vec<(usize, [f32; NUM_DIRS_3D])> = boundary_cells
        .into_par_iter()
        .map(|(idx, x, y, z)| {
            let mut qs = [-1.0f32; NUM_DIRS_3D];
            let ox = ((x as f64) + 0.5) * dx;
            let oy = ((y as f64) + 0.5) * dy;
            let oz = ((z as f64) + 0.5) * dz;

            let bx = (((ox / lx) * (BINS_3D as f64)).floor() as isize)
                .clamp(0, (BINS_3D - 1) as isize) as usize;
            let by = (((oy / ly) * (BINS_3D as f64)).floor() as isize)
                .clamp(0, (BINS_3D - 1) as isize) as usize;
            let bz = (((oz / lz) * (BINS_3D as f64)).floor() as isize)
                .clamp(0, (BINS_3D - 1) as isize) as usize;
            let bin_tris = &bins_3d[(bz * BINS_3D + by) * BINS_3D + bx];

            for i in 1..NUM_DIRS_3D {
                let sx = x as i32 - CX3[i];
                let sy = y as i32 - CY3[i];
                let sz = z as i32 - CZ3[i];
                if sx < 0
                    || sx >= nx as i32
                    || sy < 0
                    || sy >= ny as i32
                    || sz < 0
                    || sz >= nz as i32
                {
                    continue;
                }
                let sidx = ((sz as usize) * ny_u + (sy as usize)) * nx_u + (sx as usize);
                if solid_mask[sidx] == 0 {
                    continue;
                }

                // Cast ray from fluid cell toward solid neighbor (-c_i)
                let rx = -(CX3[i] as f64) * dx;
                let ry = -(CY3[i] as f64) * dy;
                let rz = -(CZ3[i] as f64) * dz;
                let bmin_x = ox.min(ox + rx) - 1e-6;
                let bmax_x = ox.max(ox + rx) + 1e-6;
                let bmin_y = oy.min(oy + ry) - 1e-6;
                let bmax_y = oy.max(oy + ry) + 1e-6;
                let bmin_z = oz.min(oz + rz) - 1e-6;
                let bmax_z = oz.max(oz + rz) + 1e-6;

                let mut best_t = 1.0f64;
                let mut hit = false;
                for &ti in bin_tris {
                    let tb = &boxes[ti];
                    if tb.max_x < bmin_x
                        || tb.min_x > bmax_x
                        || tb.max_y < bmin_y
                        || tb.min_y > bmax_y
                        || tb.max_z < bmin_z
                        || tb.min_z > bmax_z
                    {
                        continue;
                    }
                    if let Some(t) = ray_triangle_t(ox, oy, oz, rx, ry, rz, &tb.tri) {
                        if t <= best_t {
                            best_t = t;
                            hit = true;
                        }
                    }
                }
                qs[i] = if hit {
                    (best_t as f32).clamp(0.02, 0.98)
                } else {
                    0.5
                };
            }
            (idx, qs)
        })
        .collect();

    for (idx, qs) in cell_results {
        for i in 1..NUM_DIRS_3D {
            if qs[i] > 0.0 {
                q_arr[i * n_cells + idx] = qs[i];
            }
        }
    }

    q_arr
}

#[cfg(test)]
mod tests {
    use super::*;

    fn unit_cube_triangles(min: Point3, max: Point3) -> Vec<[Point3; 3]> {
        let p000 = Point3::new(min.x, min.y, min.z);
        let p100 = Point3::new(max.x, min.y, min.z);
        let p110 = Point3::new(max.x, max.y, min.z);
        let p010 = Point3::new(min.x, max.y, min.z);
        let p001 = Point3::new(min.x, min.y, max.z);
        let p101 = Point3::new(max.x, min.y, max.z);
        let p111 = Point3::new(max.x, max.y, max.z);
        let p011 = Point3::new(min.x, max.y, max.z);

        vec![
            [p000, p110, p100],
            [p000, p010, p110], // -Z
            [p001, p101, p111],
            [p001, p111, p011], // +Z
            [p000, p100, p101],
            [p000, p101, p001], // -Y
            [p010, p111, p110],
            [p010, p011, p111], // +Y
            [p000, p001, p011],
            [p000, p011, p010], // -X
            [p100, p110, p111],
            [p100, p111, p101], // +X
        ]
    }

    #[test]
    fn voxelizes_watertight_cube_accurately() {
        let tris = unit_cube_triangles(Point3::new(0.25, 0.25, 0.25), Point3::new(0.75, 0.75, 0.75));
        let (nx, ny, nz) = (32, 32, 32);
        let mut mask = vec![0u8; (nx * ny * nz) as usize];
        let marked = voxelize_stl_triangles(&tris, nx, ny, nz, 1.0, 1.0, 1.0, &mut mask);

        // Cube is 0.5^3 = 0.125 of unit domain -> 0.125 * 32^3 = 4096 cells (16x16x16).
        assert_eq!(marked, 4096);
        let (char_len, frontal) = compute_mask_metrics(&mask, nx, ny, nz);
        assert!((char_len - 16.0).abs() < 1e-3);
        assert!((frontal - 256.0).abs() < 1e-3);
    }

    #[test]
    fn inverted_mask_marks_interior_fluid_and_exterior_solid() {
        let tris = unit_cube_triangles(Point3::new(0.0, 0.25, 0.25), Point3::new(1.0, 0.75, 0.75));
        let (nx, ny, nz) = (16, 16, 16);
        let mut mask = vec![0u8; (nx * ny * nz) as usize];
        let marked = voxelize_stl_triangles(&tris, nx, ny, nz, 1.0, 1.0, 1.0, &mut mask);
        assert_eq!(marked, 16 * 8 * 8);
        for s in &mut mask {
            *s = if *s == 0 { 1 } else { 0 };
        }
        // Center is fluid (0), corner is solid (1)
        let center_idx = (8 * ny * nx + 8 * nx + 8) as usize;
        let corner_idx = 0usize;
        assert_eq!(mask[center_idx], 0);
        assert_eq!(mask[corner_idx], 1);
    }
}
