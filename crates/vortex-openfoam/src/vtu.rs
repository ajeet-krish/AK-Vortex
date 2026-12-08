use std::fmt::Write as _;
use std::fs;
use std::path::Path;

use vortex_ir::FieldSnapshot;

pub fn export_vtk_structured_points(
    snapshot: &FieldSnapshot,
    path: &Path,
) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }

    let nx = snapshot.nx;
    let ny = snapshot.ny;
    let n_pts = (nx * ny) as usize;

    let mut out = String::with_capacity(n_pts * 32);
    writeln!(out, "# vtk DataFile Version 3.0").map_err(|e| e.to_string())?;
    writeln!(out, "AK-Vortex 2.0 FieldSnapshot step {}", snapshot.step)
        .map_err(|e| e.to_string())?;
    writeln!(out, "ASCII").map_err(|e| e.to_string())?;
    writeln!(out, "DATASET STRUCTURED_POINTS").map_err(|e| e.to_string())?;
    writeln!(out, "DIMENSIONS {nx} {ny} 1").map_err(|e| e.to_string())?;
    writeln!(out, "ORIGIN 0 0 0").map_err(|e| e.to_string())?;
    writeln!(out, "SPACING 1 1 1").map_err(|e| e.to_string())?;
    writeln!(out, "POINT_DATA {n_pts}").map_err(|e| e.to_string())?;

    writeln!(out, "VECTORS velocity float").map_err(|e| e.to_string())?;
    for i in 0..n_pts {
        writeln!(out, "{:.6} {:.6} 0", snapshot.u[i], snapshot.v[i])
            .map_err(|e| e.to_string())?;
    }

    writeln!(out, "SCALARS pressure float 1").map_err(|e| e.to_string())?;
    writeln!(out, "LOOKUP_TABLE default").map_err(|e| e.to_string())?;
    for i in 0..n_pts {
        writeln!(out, "{:.6}", snapshot.pressure[i]).map_err(|e| e.to_string())?;
    }

    writeln!(out, "SCALARS vorticity float 1").map_err(|e| e.to_string())?;
    writeln!(out, "LOOKUP_TABLE default").map_err(|e| e.to_string())?;
    for i in 0..n_pts {
        writeln!(out, "{:.6}", snapshot.vorticity[i]).map_err(|e| e.to_string())?;
    }

    fs::write(path, out).map_err(|e| e.to_string())
}

pub fn parse_vtk_structured_points(content: &str) -> Result<FieldSnapshot, String> {
    let mut nx = 0u32;
    let mut ny = 0u32;
    let mut lines = content.lines().map(|l| l.trim()).filter(|l| !l.is_empty());

    while let Some(line) = lines.next() {
        if let Some(rest) = line.strip_prefix("DIMENSIONS ") {
            let dims: Vec<u32> = rest
                .split_whitespace()
                .filter_map(|t| t.parse::<u32>().ok())
                .collect();
            if dims.len() >= 2 {
                nx = dims[0];
                ny = dims[1];
                break;
            }
        }
    }

    if nx == 0 || ny == 0 {
        return Err("Missing DIMENSIONS in VTK file".to_string());
    }
    let n_pts = (nx * ny) as usize;
    let mut u = vec![0.0f32; n_pts];
    let mut v = vec![0.0f32; n_pts];
    let mut speed = vec![0.0f32; n_pts];
    let mut pressure = vec![0.0f32; n_pts];
    let mut vorticity = vec![0.0f32; n_pts];

    while let Some(line) = lines.next() {
        if line.starts_with("VECTORS velocity") {
            for i in 0..n_pts {
                let row = lines.next().ok_or("Truncated velocity vectors")?;
                let vals: Vec<f32> = row
                    .split_whitespace()
                    .filter_map(|t| t.parse::<f32>().ok())
                    .collect();
                if vals.len() >= 2 {
                    u[i] = vals[0];
                    v[i] = vals[1];
                    speed[i] = (u[i] * u[i] + v[i] * v[i]).sqrt();
                }
            }
        } else if line.starts_with("SCALARS pressure") {
            let _ = lines.next(); // LOOKUP_TABLE
            for p_slot in &mut pressure {
                let row = lines.next().ok_or("Truncated pressure scalars")?;
                *p_slot = row.parse::<f32>().unwrap_or(0.0);
            }
        } else if line.starts_with("SCALARS vorticity") {
            let _ = lines.next(); // LOOKUP_TABLE
            for w_slot in &mut vorticity {
                let row = lines.next().ok_or("Truncated vorticity scalars")?;
                *w_slot = row.parse::<f32>().unwrap_or(0.0);
            }
        }
    }

    Ok(FieldSnapshot {
        nx,
        ny,
        step: 0,
        u,
        v,
        speed,
        rho: vec![1.0f32; n_pts],
        pressure,
        vorticity,
        solid: vec![0u8; n_pts],
    })
}
