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

    let row_hits: Vec<Vec<usize>> = (0..(ny_u * nz_u))
        .into_par_iter()
        .map(|yz| {
            let z = yz / ny_u;
            let y = yz % ny_u;
            // Tiny deterministic offset avoids ray hits on shared triangle edges/vertices.
            let py = ((y as f64) + 0.5) * dy + 1.13e-9;
            let pz = ((z as f64) + 0.5) * dz + 1.37e-9;

            let mut hits = Vec::<f64>::new();
            for tb in &tri_boxes {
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
}
