use std::env;
use std::fmt::Write as _;
use std::fs;
use std::path::{Path, PathBuf};
use std::process;
use std::time::Instant;

use serde::Serialize;
use vortex_compressible::{CompressibleBc, CompressibleConfig3D, CompressibleSolver3D};
use vortex_ir::{
    safe_case_token, CaseDocument, Dimension, FieldSnapshot, FieldSnapshot3D, SolverBackend,
    SolverTelemetry, SurfaceField3D,
};
use vortex_lbm::{
    extract_surface_3d, thermal::{CpuThermalSolver2D, GpuThermalSolver2D, ThermalConfig2D, ThermalSnapshot2D},
    CpuLbmSolver, CpuLbmSolver3D, LbmConfig, LbmConfig3D, LbmEngine,
    LbmEngine3D,
};

#[derive(Debug, PartialEq, Eq)]
enum Command {
    Help,
    Validate,
    Vv3D {
        prefer_gpu: bool,
        out_dir: PathBuf,
    },
    SodTube {
        out_dir: PathBuf,
    },
    InitCase {
        preset: String,
        out_path: PathBuf,
    },
    Run {
        case_path: PathBuf,
        steps: u32,
        prefer_gpu: bool,
        out_dir: Option<PathBuf>,
        avg_from: u32,
    },
    Thermal {
        case_path: PathBuf,
        steps: u32,
        prefer_gpu: bool,
        out_dir: Option<PathBuf>,
    },
    Cht {
        config_path: PathBuf,
        out_dir: Option<PathBuf>,
    },
    Steady {
        config_path: PathBuf,
    },
}

#[derive(Debug, Serialize)]
struct RunMeta {
    case_id: String,
    case_name: String,
    backend: String,
    nx: u32,
    ny: u32,
    nz: u32,
    reynolds: f64,
    steps_requested: u32,
    steps_completed: u64,
    max_speed: f32,
    residual: f32,
    cd: f32,
    cl: f32,
    diverged: bool,
    elapsed_ms: u128,
    flux_history: Vec<serde_json::Value>,
    force_history: Vec<serde_json::Value>,
}

fn print_help() {
    println!(
        "vortex 3.0.0-alpha.1 - AK-Vortex CFD solver CLI

USAGE:
  vortex run <case.json> [--steps N] [--cpu | --gpu] [--out <dir>]
  vortex init-case <preset> <out.json>
  vortex validate
  vortex vv-3d [--cpu | --gpu] [--out <dir>]
  vortex sod-tube [--out <dir>]
  vortex --help

PRESETS (for init-case):
  cavity    2D lid-driven cavity (64x64, Re=100)
  cylinder  2D circular cylinder (Re=100)
  step      2D backward-facing step (Re=100)
  orifice   2D orifice plate 1p1h (Re=100)
  nozzle    2D supersonic nozzle preset
  cavity3d  3D lid-driven cubic cavity (32x32x32, Re=100)
  sphere3d  3D sphere external flow (64x32x32, Re=100)"
    );
}

fn parse_args<I>(args: I) -> Result<Command, String>
where
    I: IntoIterator<Item = String>,
{
    let mut iter = args.into_iter();
    let _bin = iter.next();
    let Some(sub) = iter.next() else {
        return Ok(Command::Help);
    };

    match sub.as_str() {
        "-h" | "--help" | "help" => Ok(Command::Help),
        "validate" => {
            if let Some(extra) = iter.next() {
                return Err(format!("unexpected argument for validate: {extra}"));
            }
            Ok(Command::Validate)
        }
        "vv-3d" => {
            let mut prefer_gpu = true;
            let mut out_dir = PathBuf::from("output/vv_3d");
            while let Some(flag) = iter.next() {
                match flag.as_str() {
                    "--cpu" => prefer_gpu = false,
                    "--gpu" => prefer_gpu = true,
                    "--out" => {
                        let dir = iter
                            .next()
                            .ok_or_else(|| "--out requires a directory path".to_string())?;
                        out_dir = PathBuf::from(dir);
                    }
                    other => return Err(format!("unknown flag for vv-3d: {other}")),
                }
            }
            Ok(Command::Vv3D {
                prefer_gpu,
                out_dir,
            })
        }
        "sod-tube" => {
            let mut out_dir = PathBuf::from("output/bench_sod_tube");
            while let Some(flag) = iter.next() {
                match flag.as_str() {
                    "--out" => {
                        let dir = iter
                            .next()
                            .ok_or_else(|| "--out requires a directory path".to_string())?;
                        out_dir = PathBuf::from(dir);
                    }
                    other => return Err(format!("unknown flag for sod-tube: {other}")),
                }
            }
            Ok(Command::SodTube { out_dir })
        }
        "init-case" => {
            let preset = iter
                .next()
                .ok_or_else(|| "missing <preset> for init-case".to_string())?;
            let out_path = iter
                .next()
                .ok_or_else(|| "missing <out.json> for init-case".to_string())?;
            if let Some(extra) = iter.next() {
                return Err(format!("unexpected argument for init-case: {extra}"));
            }
            Ok(Command::InitCase {
                preset,
                out_path: PathBuf::from(out_path),
            })
        }
        "run" => {
            let case_path = iter
                .next()
                .ok_or_else(|| "missing <case.json> for run".to_string())?;
            let mut steps: u32 = 1000;
            let mut prefer_gpu = true;
            let mut out_dir: Option<PathBuf> = None;
            let mut avg_from: u32 = 0;

            while let Some(flag) = iter.next() {
                match flag.as_str() {
                    "--steps" => {
                        let val = iter
                            .next()
                            .ok_or_else(|| "--steps requires a positive integer".to_string())?;
                        steps = val
                            .parse::<u32>()
                            .map_err(|_| format!("invalid --steps value: {val}"))?;
                        if steps == 0 {
                            return Err("--steps must be greater than 0".to_string());
                        }
                    }
                    "--avg-from" => {
                        let val = iter
                            .next()
                            .ok_or_else(|| "--avg-from requires a non-negative integer".to_string())?;
                        avg_from = val
                            .parse::<u32>()
                            .map_err(|_| format!("invalid --avg-from value: {val}"))?;
                    }
                    "--cpu" => prefer_gpu = false,
                    "--gpu" => prefer_gpu = true,
                    "--out" => {
                        let dir = iter
                            .next()
                            .ok_or_else(|| "--out requires a directory path".to_string())?;
                        out_dir = Some(PathBuf::from(dir));
                    }
                    other => return Err(format!("unknown flag for run: {other}")),
                }
            }

            Ok(Command::Run {
                case_path: PathBuf::from(case_path),
                steps,
                prefer_gpu,
                out_dir,
                avg_from,
            })
        }
        "thermal" => {
            let case_path = iter
                .next()
                .ok_or_else(|| "missing <case.json> for thermal".to_string())?;
            let mut steps: u32 = 1000;
            let mut prefer_gpu = true;
            let mut out_dir: Option<PathBuf> = None;
            while let Some(flag) = iter.next() {
                match flag.as_str() {
                    "--steps" => {
                        let val = iter
                            .next()
                            .ok_or_else(|| "--steps requires a positive integer".to_string())?;
                        steps = val
                            .parse::<u32>()
                            .map_err(|_| format!("invalid --steps value: {val}"))?;
                        if steps == 0 {
                            return Err("--steps must be greater than 0".to_string());
                        }
                    }
                    "--cpu" => prefer_gpu = false,
                    "--gpu" => prefer_gpu = true,
                    "--out" => {
                        let dir = iter
                            .next()
                            .ok_or_else(|| "--out requires a directory path".to_string())?;
                        out_dir = Some(PathBuf::from(dir));
                    }
                    other => return Err(format!("unknown flag for thermal: {other}")),
                }
            }
            Ok(Command::Thermal {
                case_path: PathBuf::from(case_path),
                steps,
                prefer_gpu,
                out_dir,
            })
        }
        "steady" => {
            let config_path = iter
                .next()
                .ok_or_else(|| "missing <config.json> for steady".to_string())?;
            if let Some(extra) = iter.next() {
                return Err(format!("unexpected argument for steady: {extra}"));
            }
            Ok(Command::Steady { config_path: PathBuf::from(config_path) })
        }
        "cht" => {
            let config_path = iter
                .next()
                .ok_or_else(|| "missing <config.json> for cht".to_string())?;
            let mut out_dir: Option<PathBuf> = None;
            while let Some(flag) = iter.next() {
                match flag.as_str() {
                    "--out" => {
                        let dir = iter
                            .next()
                            .ok_or_else(|| "--out requires a directory path".to_string())?;
                        out_dir = Some(PathBuf::from(dir));
                    }
                    other => return Err(format!("unknown flag for cht: {other}")),
                }
            }
            Ok(Command::Cht {
                config_path: PathBuf::from(config_path),
                out_dir,
            })
        }
        other => Err(format!("unknown subcommand: {other}")),
    }
}

fn preset_case(name: &str) -> Result<CaseDocument, String> {
    match name {
        "cavity" => {
            let mut c = CaseDocument::cavity_re400();
            c.id = "2d_cavity_re100".to_string();
            c.name = "2D Lid-Driven Cavity (Re=100)".to_string();
            c.grid.nx = 64;
            c.grid.ny = 64;
            c.fluid.reynolds = 100.0;
            Ok(c)
        }
        "cylinder" => Ok(CaseDocument::cylinder_re100()),
        "step" => Ok(CaseDocument::step_re100()),
        "orifice" => Ok(CaseDocument::orifice_1p1h()),
        "nozzle" => Ok(CaseDocument::supersonic_nozzle()),
        "cavity3d" => Ok(CaseDocument::cavity_3d_re100()),
        "sphere3d" => Ok(CaseDocument::sphere_3d_re100()),
        other => Err(format!(
            "unknown preset '{other}' (expected: cavity, cylinder, step, orifice, nozzle, cavity3d, sphere3d)"
        )),
    }
}

fn format_vtk_structured_points(snap: &FieldSnapshot) -> String {
    let nx = snap.nx;
    let ny = snap.ny;
    let n_points = (nx as usize) * (ny as usize);
    let mut out = String::with_capacity(n_points * 48);

    let _ = writeln!(out, "# vtk DataFile Version 3.0");
    let _ = writeln!(out, "AK-Vortex FieldSnapshot step {}", snap.step);
    let _ = writeln!(out, "ASCII");
    let _ = writeln!(out, "DATASET STRUCTURED_POINTS");
    let _ = writeln!(out, "DIMENSIONS {nx} {ny} 1");
    let _ = writeln!(out, "ORIGIN 0 0 0");
    let _ = writeln!(out, "SPACING 1 1 1");
    let _ = writeln!(out, "POINT_DATA {n_points}");

    let _ = writeln!(out, "VECTORS velocity float");
    for i in 0..n_points {
        let u = snap.u.get(i).copied().unwrap_or(0.0);
        let v = snap.v.get(i).copied().unwrap_or(0.0);
        let _ = writeln!(out, "{u:.6e} {v:.6e} 0.0");
    }

    write_vtk_scalar(&mut out, "speed", &snap.speed, n_points);
    write_vtk_scalar(&mut out, "pressure", &snap.pressure, n_points);
    write_vtk_scalar(&mut out, "vorticity", &snap.vorticity, n_points);

    let _ = writeln!(out, "SCALARS solid int 1");
    let _ = writeln!(out, "LOOKUP_TABLE default");
    for i in 0..n_points {
        let s = snap.solid.get(i).copied().unwrap_or(0);
        let _ = writeln!(out, "{s}");
    }

    out
}

fn format_vtk_structured_points_3d(snap: &FieldSnapshot3D) -> String {
    let nx = snap.nx;
    let ny = snap.ny;
    let nz = snap.nz;
    let n_points = (nx as usize) * (ny as usize) * (nz as usize);
    let mut out = String::with_capacity(n_points * 48);

    let _ = writeln!(out, "# vtk DataFile Version 3.0");
    let _ = writeln!(out, "AK-Vortex FieldSnapshot3D step {}", snap.step);
    let _ = writeln!(out, "ASCII");
    let _ = writeln!(out, "DATASET STRUCTURED_POINTS");
    let _ = writeln!(out, "DIMENSIONS {nx} {ny} {nz}");
    let _ = writeln!(out, "ORIGIN 0 0 0");
    let _ = writeln!(out, "SPACING 1 1 1");
    let _ = writeln!(out, "POINT_DATA {n_points}");

    let _ = writeln!(out, "VECTORS velocity float");
    for i in 0..n_points {
        let u = snap.u.get(i).copied().unwrap_or(0.0);
        let v = snap.v.get(i).copied().unwrap_or(0.0);
        let w = snap.w.get(i).copied().unwrap_or(0.0);
        let _ = writeln!(out, "{u:.6e} {v:.6e} {w:.6e}");
    }

    write_vtk_scalar(&mut out, "speed", &snap.speed, n_points);
    write_vtk_scalar(&mut out, "pressure", &snap.pressure, n_points);

    let _ = writeln!(out, "SCALARS solid int 1");
    let _ = writeln!(out, "LOOKUP_TABLE default");
    for i in 0..n_points {
        let s = snap.solid.get(i).copied().unwrap_or(0);
        let _ = writeln!(out, "{s}");
    }

    out
}

fn format_surface_vtk_3d(surf: &SurfaceField3D) -> String {
    let n = surf.samples.len();
    let mut out = String::with_capacity(n * 80);
    let _ = writeln!(out, "# vtk DataFile Version 3.0");
    let _ = writeln!(out, "AK-Vortex SurfaceField3D step {}", surf.step);
    let _ = writeln!(out, "ASCII");
    let _ = writeln!(out, "DATASET POLYDATA");
    let _ = writeln!(out, "POINTS {n} float");
    for s in &surf.samples {
        let _ = writeln!(out, "{:.6e} {:.6e} {:.6e}", s.x, s.y, s.z);
    }
    let _ = writeln!(out, "VERTICES {n} {}", n * 2);
    for i in 0..n {
        let _ = writeln!(out, "1 {i}");
    }
    let _ = writeln!(out, "POINT_DATA {n}");
    let _ = writeln!(out, "VECTORS normal float");
    for s in &surf.samples {
        let _ = writeln!(out, "{:.6e} {:.6e} {:.6e}", s.nx, s.ny, s.nz);
    }
    let _ = writeln!(out, "SCALARS cp float 1");
    let _ = writeln!(out, "LOOKUP_TABLE default");
    for s in &surf.samples {
        let _ = writeln!(out, "{:.6e}", s.cp);
    }
    let _ = writeln!(out, "SCALARS pressure float 1");
    let _ = writeln!(out, "LOOKUP_TABLE default");
    for s in &surf.samples {
        let _ = writeln!(out, "{:.6e}", s.pressure);
    }
    out
}

fn write_snapshot_3d_bin(path: &Path, snap: &FieldSnapshot3D) -> Result<(), String> {
    use std::io::Write;
    let file = fs::File::create(path)
        .map_err(|e| format!("failed to create {}: {e}", path.display()))?;
    let mut w = std::io::BufWriter::new(file);
    w.write_all(b"V3D1").map_err(|e| e.to_string())?;
    w.write_all(&snap.nx.to_le_bytes()).map_err(|e| e.to_string())?;
    w.write_all(&snap.ny.to_le_bytes()).map_err(|e| e.to_string())?;
    w.write_all(&snap.nz.to_le_bytes()).map_err(|e| e.to_string())?;
    w.write_all(&snap.step.to_le_bytes()).map_err(|e| e.to_string())?;
    for slice in [&snap.u, &snap.v, &snap.w, &snap.speed, &snap.rho, &snap.pressure] {
        for &val in slice {
            w.write_all(&val.to_le_bytes()).map_err(|e| e.to_string())?;
        }
    }
    w.write_all(&snap.solid).map_err(|e| e.to_string())?;
    w.flush().map_err(|e| e.to_string())?;
    Ok(())
}

fn write_f32_bin(path: &Path, data: &[f32]) -> Result<(), String> {
    use std::io::Write;
    let file = fs::File::create(path)
        .map_err(|e| format!("failed to create {}: {e}", path.display()))?;
    let mut w = std::io::BufWriter::new(file);
    for &val in data {
        w.write_all(&val.to_le_bytes()).map_err(|e| e.to_string())?;
    }
    w.flush().map_err(|e| e.to_string())?;
    Ok(())
}

fn write_temperature_3d_bin(path: &Path, nx: u32, ny: u32, nz: u32, data: &[f32]) -> Result<(), String> {
    use std::io::Write;
    let file = fs::File::create(path)
        .map_err(|e| format!("failed to create {}: {e}", path.display()))?;
    let mut w = std::io::BufWriter::new(file);
    w.write_all(b"T3D1").map_err(|e| e.to_string())?;
    w.write_all(&nx.to_le_bytes()).map_err(|e| e.to_string())?;
    w.write_all(&ny.to_le_bytes()).map_err(|e| e.to_string())?;
    w.write_all(&nz.to_le_bytes()).map_err(|e| e.to_string())?;
    for &val in data {
        w.write_all(&val.to_le_bytes()).map_err(|e| e.to_string())?;
    }
    w.flush().map_err(|e| e.to_string())?;
    Ok(())
}

fn write_vtk_scalar(out: &mut String, name: &str, data: &[f32], n_points: usize) {
    let _ = writeln!(out, "SCALARS {name} float 1");
    let _ = writeln!(out, "LOOKUP_TABLE default");
    for i in 0..n_points {
        let val = data.get(i).copied().unwrap_or(0.0);
        let _ = writeln!(out, "{val:.6e}");
    }
}

fn write_parent_dir(path: &Path) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            fs::create_dir_all(parent)
                .map_err(|e| format!("failed to create directory {}: {e}", parent.display()))?;
        }
    }
    Ok(())
}

fn cmd_init_case(preset: &str, out_path: &Path) -> Result<(), String> {
    let case = preset_case(preset)?;
    write_parent_dir(out_path)?;
    let json = serde_json::to_string_pretty(&case)
        .map_err(|e| format!("failed to serialize case: {e}"))?;
    fs::write(out_path, format!("{json}\n"))
        .map_err(|e| format!("failed to write {}: {e}", out_path.display()))?;
    println!("Wrote preset '{preset}' to {}", out_path.display());
    Ok(())
}

fn cmd_run(
    case_path: &Path,
    steps: u32,
    prefer_gpu: bool,
    out_dir: Option<PathBuf>,
    avg_from: u32,
) -> Result<(), String> {
    let raw = fs::read_to_string(case_path)
        .map_err(|e| format!("failed to read {}: {e}", case_path.display()))?;
    let case: CaseDocument = serde_json::from_str(&raw)
        .map_err(|e| format!("failed to parse {}: {e}", case_path.display()))?;

    let target_dir = out_dir.unwrap_or_else(|| {
        PathBuf::from("output").join(safe_case_token(&case.id))
    });
    fs::create_dir_all(&target_dir)
        .map_err(|e| format!("failed to create {}: {e}", target_dir.display()))?;

    let start = Instant::now();
    let chunk_size: u32 = 250;
    let mut remaining = steps;
    let mut last_tel = SolverTelemetry::default();
    let mut flux_history: Vec<serde_json::Value> = Vec::new();
    let mut force_history: Vec<serde_json::Value> = Vec::new();
    let mut flux_q_prev: Option<f64> = None;
    let backend: String;

    match case.dimension {
        Dimension::D2 => {
            let mut engine = LbmEngine::from_case(&case, prefer_gpu);
            backend = engine.backend_label().to_string();
            while remaining > 0 {
                let batch = remaining.min(chunk_size);
                last_tel = engine.step(batch);
                remaining -= batch;
                if last_tel.diverged {
                    eprintln!(
                        "Warning: solver diverged at step {} (max_speed={:.4e})",
                        last_tel.step, last_tel.max_speed
                    );
                    break;
                }
            }
            let snap = engine.snapshot();
            let snap_path = target_dir.join("snapshot.json");
            let snap_json = serde_json::to_string(&snap)
                .map_err(|e| format!("failed to serialize snapshot.json: {e}"))?;
            fs::write(&snap_path, snap_json)
                .map_err(|e| format!("failed to write {}: {e}", snap_path.display()))?;

            let vtk_path = target_dir.join("field.vtk");
            let vtk_text = format_vtk_structured_points(&snap);
            fs::write(&vtk_path, vtk_text)
                .map_err(|e| format!("failed to write {}: {e}", vtk_path.display()))?;
        }
        Dimension::D3 if case.backend == SolverBackend::CompressibleFvm => {
            let cfg = CompressibleConfig3D::from_case(&case);
            let mut solver = CompressibleSolver3D::new(cfg);
            backend = "Compressible-FVM-3D (HLLC/MUSCL)".to_string();
            while remaining > 0 {
                let batch = remaining.min(chunk_size);
                last_tel = solver.step(batch);
                remaining -= batch;
                if last_tel.diverged {
                    eprintln!(
                        "Warning: compressible solver diverged at step {} (max_speed={:.4e})",
                        last_tel.step, last_tel.max_speed
                    );
                    break;
                }
            }

            let snap = solver.snapshot_3d();
            let mach_arr = solver.mach_field();
            let n_cells = (snap.nx as usize) * (snap.ny as usize) * (snap.nz as usize);

            write_snapshot_3d_bin(&target_dir.join("snapshot_3d.bin"), &snap)?;
            write_f32_bin(&target_dir.join("mach_3d.bin"), &mach_arr)?;

            if n_cells <= 150_000 {
                let snap_path = target_dir.join("snapshot_3d.json");
                let snap_json = serde_json::to_string(&snap)
                    .map_err(|e| format!("failed to serialize snapshot_3d.json: {e}"))?;
                fs::write(&snap_path, snap_json)
                    .map_err(|e| format!("failed to write {}: {e}", snap_path.display()))?;

                let mach_path = target_dir.join("mach_3d.json");
                let mach_json = serde_json::to_string(&mach_arr)
                    .map_err(|e| format!("failed to serialize mach_3d.json: {e}"))?;
                fs::write(&mach_path, mach_json)
                    .map_err(|e| format!("failed to write {}: {e}", mach_path.display()))?;

                let mut vtk_text = format_vtk_structured_points_3d(&snap);
                write_vtk_scalar(&mut vtk_text, "mach", &mach_arr, mach_arr.len());
                let vtk_path = target_dir.join("field.vtk");
                fs::write(&vtk_path, vtk_text)
                    .map_err(|e| format!("failed to write {}: {e}", vtk_path.display()))?;
            }

            if snap.solid.iter().any(|&s| s != 0) {
                let surf = solver.surface_cp();
                last_tel.cd = surf.cd;
                last_tel.cl = surf.cl;

                let surf_json_path = target_dir.join("surface_cp.json");
                let surf_json = serde_json::to_string(&surf)
                    .map_err(|e| format!("failed to serialize surface_cp.json: {e}"))?;
                fs::write(&surf_json_path, surf_json)
                    .map_err(|e| format!("failed to write {}: {e}", surf_json_path.display()))?;

                let surf_vtk_path = target_dir.join("surface_cp.vtk");
                let surf_vtk = format_surface_vtk_3d(&surf);
                fs::write(&surf_vtk_path, surf_vtk)
                    .map_err(|e| format!("failed to write {}: {e}", surf_vtk_path.display()))?;
            }
        }
        Dimension::D3 => {
            let mut engine = LbmEngine3D::from_case(&case, prefer_gpu);
            backend = engine.backend_label().to_string();
            let mut acc: Option<(Vec<f32>, Vec<f32>, Vec<f32>, Vec<f32>, Vec<f32>, Vec<f32>)> = None;
            let mut samples: u64 = 0;
            while remaining > 0 {
                let batch = remaining.min(chunk_size);
                last_tel = engine.step(batch);
                remaining -= batch;
                if case.thermal.is_some() && !last_tel.diverged {
                    let tpar = case.thermal.as_ref().unwrap();
                    let dTref = (tpar.wall_temp - tpar.ambient_temp).abs();
                    let theta_wall = ((tpar.wall_temp - tpar.ambient_temp) / dTref) as f32;
                    let dx_m = { let cfg = engine.config(); case.grid.lx / cfg.nx as f64 };
                    if let Some(th) = engine.snapshot_temperature() {
                        let cfg = engine.config();
                        let solid = &cfg.solid_mask;
                        let nx = cfg.nx as usize; let ny = cfg.ny as usize; let nz = cfg.nz as usize;
                        let mut qsum = 0.0f64;
                        for z in 1..nz.saturating_sub(1) {
                            for y in 1..ny.saturating_sub(1) {
                                let row = (z * ny + y) * nx;
                                for x in 1..nx.saturating_sub(1) {
                                    let idx = row + x;
                                    if solid[idx] != 0 { continue; }
                                    let cell = th[idx];
                                    if !cell.is_finite() { continue; }
                                    let mut nb = 0i32;
                                    if solid[idx - 1] != 0 { nb += 1; }
                                    if solid[idx + 1] != 0 { nb += 1; }
                                    if solid[idx - nx] != 0 { nb += 1; }
                                    if solid[idx + nx] != 0 { nb += 1; }
                                    if solid[idx - nx * ny] != 0 { nb += 1; }
                                    if solid[idx + nx * ny] != 0 { nb += 1; }
                                    if nb > 0 {
                                        qsum += (theta_wall - cell) as f64 * nb as f64 / (0.5 * dx_m) * dx_m * dx_m;
                                    }
                                }
                            }
                        }
                        let q_w = qsum * 0.0261 * dTref;
                        flux_history.push(serde_json::json!({
                            "step": last_tel.step,
                            "q_surface_proxy_w": q_w,
                            "drift_pct_vs_prev": flux_q_prev.map(|p| 100.0 * (q_w - p) / p.abs().max(1e-9)).unwrap_or(0.0)
                        }));
                        flux_q_prev = Some(q_w);
                    }
                }
                if avg_from > 0 && last_tel.step >= avg_from as u64 && !last_tel.diverged {
                    let s3 = engine.snapshot_3d();
                    let ncur = s3.u.len();
                    if acc.is_none() {
                        acc = Some((vec![0.0f32; ncur], vec![0.0f32; ncur], vec![0.0f32; ncur],
                                    vec![0.0f32; ncur], vec![0.0f32; ncur], vec![0.0f32; ncur]));
                    }
                    let (acc_u, acc_v, acc_w, acc_speed, acc_rho, acc_p) = acc.as_mut().unwrap();
                    for i in 0..ncur {
                        acc_u[i] += s3.u[i];
                        acc_v[i] += s3.v[i];
                        acc_w[i] += s3.w[i];
                        acc_speed[i] += s3.speed[i];
                        acc_rho[i] += s3.rho[i];
                        acc_p[i] += s3.pressure[i];
                    }
                    samples += 1;
                    // Instantaneous surface force sample for running-mean drift check.
                    let cfg3d = engine.config();
                    let cell_area_phys = (case.grid.ly / case.grid.ny as f64)
                        * (case.grid.lz / case.grid.nz as f64);
                    let ref_area_phys = (cfg3d.ref_area as f64 * cell_area_phys) as f32;
                    let surf_s = extract_surface_3d(
                        &s3,
                        case.grid.lx,
                        case.grid.ly,
                        case.grid.lz,
                        cfg3d.u_inflow,
                        ref_area_phys,
                    );
                    force_history.push(serde_json::json!({
                        "step": last_tel.step,
                        "cd": surf_s.cd,
                        "cl": surf_s.cl,
                        "cz": surf_s.cz
                    }));
                }
                if last_tel.diverged {
                    eprintln!(
                        "Warning: 3D solver diverged at step {} (max_speed={:.4e})",
                        last_tel.step, last_tel.max_speed
                    );
                    break;
                }
            }
            let snap = engine.snapshot_3d();
            let n_cells = (snap.nx as usize) * (snap.ny as usize) * (snap.nz as usize);
            write_snapshot_3d_bin(&target_dir.join("snapshot_3d.bin"), &snap)?;
            if avg_from > 0 && samples > 0 && acc.is_some() {
                let (acc_u, acc_v, acc_w, acc_speed, acc_rho, acc_p) = acc.unwrap();
                let inv = 1.0 / samples as f32;
                let avg = FieldSnapshot3D {
                    nx: snap.nx,
                    ny: snap.ny,
                    nz: snap.nz,
                    step: snap.step,
                    u: acc_u.iter().map(|&x| x * inv).collect(),
                    v: acc_v.iter().map(|&x| x * inv).collect(),
                    w: acc_w.iter().map(|&x| x * inv).collect(),
                    speed: acc_speed.iter().map(|&x| x * inv).collect(),
                    rho: acc_rho.iter().map(|&x| x * inv).collect(),
                    pressure: acc_p.iter().map(|&x| x * inv).collect(),
                    solid: snap.solid.clone(),
                };
                write_snapshot_3d_bin(&target_dir.join("snapshot_avg_3d.bin"), &avg)?;
                let cfg3d = engine.config();
                let cell_area_phys = (case.grid.ly / case.grid.ny as f64)
                    * (case.grid.lz / case.grid.nz as f64);
                let ref_area_phys = (cfg3d.ref_area as f64 * cell_area_phys) as f32;
                let surf_avg = extract_surface_3d(
                    &avg,
                    case.grid.lx,
                    case.grid.ly,
                    case.grid.lz,
                    cfg3d.u_inflow,
                    ref_area_phys,
                );
                fs::write(
                    target_dir.join("surface_cp_avg.json"),
                    serde_json::to_string(&surf_avg).map_err(|e| e.to_string())?,
                )
                .map_err(|e| e.to_string())?;
                fs::write(
                    target_dir.join("surface_cp_avg.vtk"),
                    format_surface_vtk_3d(&surf_avg),
                )
                .map_err(|e| e.to_string())?;
                eprintln!("Averaged snapshot written from {} samples (avg_from={})", samples, avg_from);
                eprintln!("Averaged surface Cp: cd={:.5}, cl={:.5}, cz={:.5}", surf_avg.cd, surf_avg.cl, surf_avg.cz);
            }
            if case.thermal.is_some() {
                let theta = engine
                    .snapshot_temperature()
                    .ok_or_else(|| "thermal 3D requires GPU LBM backend; temperature unavailable".to_string())?;
                write_temperature_3d_bin(&target_dir.join("theta_3d.bin"), snap.nx, snap.ny, snap.nz, &theta)?;
            }

            if n_cells <= 150_000 {
                let snap_path = target_dir.join("snapshot_3d.json");
                let snap_json = serde_json::to_string(&snap)
                    .map_err(|e| format!("failed to serialize snapshot_3d.json: {e}"))?;
                fs::write(&snap_path, snap_json)
                    .map_err(|e| format!("failed to write {}: {e}", snap_path.display()))?;

                let vtk_path = target_dir.join("field.vtk");
                let vtk_text = format_vtk_structured_points_3d(&snap);
                fs::write(&vtk_path, vtk_text)
                    .map_err(|e| format!("failed to write {}: {e}", vtk_path.display()))?;
            }

            if snap.solid.iter().any(|&s| s != 0) {
                let cfg3d = engine.config();
                let cell_area_phys = (case.grid.ly / case.grid.ny as f64)
                    * (case.grid.lz / case.grid.nz as f64);
                let ref_area_phys = (cfg3d.ref_area as f64 * cell_area_phys) as f32;
                let surf = extract_surface_3d(
                    &snap,
                    case.grid.lx,
                    case.grid.ly,
                    case.grid.lz,
                    cfg3d.u_inflow,
                    ref_area_phys,
                );
                last_tel.cd = surf.cd;
                last_tel.cl = surf.cl;

                let surf_json_path = target_dir.join("surface_cp.json");
                let surf_json = serde_json::to_string(&surf)
                    .map_err(|e| format!("failed to serialize surface_cp.json: {e}"))?;
                fs::write(&surf_json_path, surf_json)
                    .map_err(|e| format!("failed to write {}: {e}", surf_json_path.display()))?;

                let surf_vtk_path = target_dir.join("surface_cp.vtk");
                let surf_vtk = format_surface_vtk_3d(&surf);
                fs::write(&surf_vtk_path, surf_vtk)
                    .map_err(|e| format!("failed to write {}: {e}", surf_vtk_path.display()))?;
            }
        }
    }

    let elapsed_ms = start.elapsed().as_millis();

    let meta = RunMeta {
        case_id: case.id.clone(),
        case_name: case.name.clone(),
        backend: backend.clone(),
        nx: case.grid.nx,
        ny: case.grid.ny,
        nz: case.grid.nz,
        reynolds: case.fluid.reynolds,
        steps_requested: steps,
        steps_completed: last_tel.step,
        max_speed: last_tel.max_speed,
        residual: last_tel.residual,
        cd: last_tel.cd,
        cl: last_tel.cl,
        diverged: last_tel.diverged,
        elapsed_ms,
        flux_history,
        force_history,
    };

    let meta_path = target_dir.join("meta.json");
    let meta_json = serde_json::to_string_pretty(&meta)
        .map_err(|e| format!("failed to serialize meta.json: {e}"))?;
    fs::write(&meta_path, format!("{meta_json}\n"))
        .map_err(|e| format!("failed to write {}: {e}", meta_path.display()))?;

    println!(
        "Completed '{}' via {} in {} ms ({} steps, max_speed={:.4}, cd={:.4}, cl={:.4})",
        case.id, backend, elapsed_ms, last_tel.step, last_tel.max_speed, last_tel.cd, last_tel.cl
    );
    println!("Outputs written to {}", target_dir.display());
    if last_tel.diverged {
        return Err("simulation diverged".to_string());
    }
    Ok(())
}

fn cmd_validate() -> Result<(), String> {
    println!("| Benchmark | Grid | Steps | Max Speed | Cd | Status |");
    println!("| :--- | :--- | ---: | ---: | ---: | :--- |");

    // 1. 2D Cavity Re=100 smoke verification (matches vortex-lbm unit test)
    let mut cavity = CaseDocument::cavity_re400();
    cavity.grid.nx = 64;
    cavity.grid.ny = 64;
    cavity.fluid.reynolds = 100.0;
    let mut cav_solver = CpuLbmSolver::new(LbmConfig::from_case(&cavity));
    let cav_tel = cav_solver.step(300);
    let cav_snap = cav_solver.snapshot();
    let nx = cav_snap.nx as usize;
    let ny = cav_snap.ny as usize;
    let upper_u = cav_snap.u[(ny - 3) * nx + nx / 2];
    let lower_u = cav_snap.u[(ny / 3) * nx + nx / 2];
    let cav_ok = !cav_tel.diverged && upper_u > 0.0 && lower_u < 0.0;
    println!(
        "| 2D Cavity (Re=100) | 64x64 | {} | {:.4} | n/a | {} |",
        cav_tel.step,
        cav_tel.max_speed,
        if cav_ok { "PASS" } else { "FAIL" }
    );

    // 2. 2D Cylinder Re=100 smoke verification
    let mut cyl = CaseDocument::cylinder_re100();
    cyl.grid.nx = 128;
    cyl.grid.ny = 64;
    let mut cyl_solver = CpuLbmSolver::new(LbmConfig::from_case(&cyl));
    let cyl_tel = cyl_solver.step(150);
    let cyl_ok = !cyl_tel.diverged && cyl_tel.max_speed > 0.01 && cyl_tel.cd > 0.0;
    println!(
        "| 2D Cylinder (Re=100) | 128x64 | {} | {:.4} | {:.4} | {} |",
        cyl_tel.step,
        cyl_tel.max_speed,
        cyl_tel.cd,
        if cyl_ok { "PASS" } else { "FAIL" }
    );

    // 3. 3D Cavity Re=100 smoke verification
    let mut cav3d = CaseDocument::cavity_3d_re100();
    cav3d.grid.nx = 20;
    cav3d.grid.ny = 20;
    cav3d.grid.nz = 20;
    let mut cav3d_solver = CpuLbmSolver3D::new(LbmConfig3D::from_case(&cav3d));
    let cav3d_tel = cav3d_solver.step(100);
    let cav3d_snap = cav3d_solver.snapshot_3d();
    let nx3 = cav3d_snap.nx as usize;
    let ny3 = cav3d_snap.ny as usize;
    let nz3 = cav3d_snap.nz as usize;
    let upper_u3 = cav3d_snap.u[((nz3 / 2) * ny3 + (ny3 - 2)) * nx3 + (nx3 / 2)];
    let cav3d_ok = !cav3d_tel.diverged && upper_u3 > 0.0;
    println!(
        "| 3D Cavity (Re=100) | 20x20x20 | {} | {:.4} | n/a | {} |",
        cav3d_tel.step,
        cav3d_tel.max_speed,
        if cav3d_ok { "PASS" } else { "FAIL" }
    );

    if cav_ok && cyl_ok && cav3d_ok {
        Ok(())
    } else {
        Err("one or more validation smoke benchmarks failed".to_string())
    }
}

#[derive(Debug, Serialize)]
struct VvBenchmarkResult {
    name: String,
    grid: String,
    backend: String,
    steps: u64,
    metric_name: String,
    measured: f32,
    reference: f32,
    passed: bool,
    elapsed_ms: u128,
}

fn run_engine_3d_steps(case: &CaseDocument, steps: u32, prefer_gpu: bool) -> (LbmEngine3D, SolverTelemetry) {
    let mut engine = LbmEngine3D::from_case(case, prefer_gpu);
    let chunk = 250u32;
    let mut rem = steps;
    let mut tel = SolverTelemetry::default();
    while rem > 0 {
        let batch = rem.min(chunk);
        tel = engine.step(batch);
        rem -= batch;
        if tel.diverged {
            break;
        }
    }
    (engine, tel)
}

fn cmd_vv_3d(prefer_gpu: bool, out_dir: &Path) -> Result<(), String> {
    fs::create_dir_all(out_dir)
        .map_err(|e| format!("failed to create {}: {e}", out_dir.display()))?;

    let mut results = Vec::new();
    println!("| 3D Benchmark | Grid | Backend | Steps | Metric | Measured | Reference | Status |");
    println!("| :--- | :--- | :--- | ---: | :--- | ---: | ---: | :--- |");

    // 1. 3D Cubic Cavity (Re=100)
    {
        let t0 = Instant::now();
        let case = CaseDocument::cavity_3d_re100();
        let (engine, tel) = run_engine_3d_steps(&case, 800, prefer_gpu);
        let snap = engine.snapshot_3d();
        let nx = snap.nx as usize;
        let ny = snap.ny as usize;
        let nz = snap.nz as usize;
        let upper_u = snap.u[((nz / 2) * ny + (ny - 2)) * nx + (nx / 2)];
        let lower_u = snap.u[((nz / 2) * ny + (ny / 3)) * nx + (nx / 2)];
        let ok = !tel.diverged && upper_u > 0.0 && lower_u < 0.0;
        let rec = VvBenchmarkResult {
            name: "3D Cubic Cavity (Re=100)".to_string(),
            grid: format!("{}x{}x{}", case.grid.nx, case.grid.ny, case.grid.nz),
            backend: engine.backend_label().to_string(),
            steps: tel.step,
            metric_name: "Upper/Lower u sign".to_string(),
            measured: upper_u,
            reference: case.fluid.u_inflow as f32,
            passed: ok,
            elapsed_ms: t0.elapsed().as_millis(),
        };
        println!(
            "| {} | {} | {} | {} | {} | {:.4} | {:.4} | {} |",
            rec.name, rec.grid, rec.backend, rec.steps, rec.metric_name, rec.measured, rec.reference,
            if rec.passed { "PASS" } else { "FAIL" }
        );
        results.push(rec);
    }

    // 2. 3D Sphere Analytic (Re=100)
    {
        let t0 = Instant::now();
        let case = CaseDocument::sphere_3d_re100();
        let (engine, tel) = run_engine_3d_steps(&case, 800, prefer_gpu);
        let snap = engine.snapshot_3d();
        let cfg = LbmConfig3D::from_case(&case);
        let cell_area = (case.grid.ly / case.grid.ny as f64) * (case.grid.lz / case.grid.nz as f64);
        let surf = extract_surface_3d(
            &snap,
            case.grid.lx,
            case.grid.ly,
            case.grid.lz,
            cfg.u_inflow,
            (cfg.ref_area as f64 * cell_area) as f32,
        );
        let ok = !tel.diverged && surf.cd > 0.3 && surf.cd < 3.0;
        let rec = VvBenchmarkResult {
            name: "3D Sphere Analytic (Re=100)".to_string(),
            grid: format!("{}x{}x{}", case.grid.nx, case.grid.ny, case.grid.nz),
            backend: engine.backend_label().to_string(),
            steps: tel.step,
            metric_name: "Cd".to_string(),
            measured: surf.cd,
            reference: 1.09,
            passed: ok,
            elapsed_ms: t0.elapsed().as_millis(),
        };
        println!(
            "| {} | {} | {} | {} | {} | {:.4} | {:.4} | {} |",
            rec.name, rec.grid, rec.backend, rec.steps, rec.metric_name, rec.measured, rec.reference,
            if rec.passed { "PASS" } else { "FAIL" }
        );
        results.push(rec);
    }

    // 3. 3D Sphere STL (Re=100)
    {
        let t0 = Instant::now();
        let raw = fs::read_to_string("cases/3d_sphere_stl_re100.json")
            .map_err(|e| format!("failed to read cases/3d_sphere_stl_re100.json: {e}"))?;
        let case: CaseDocument = serde_json::from_str(&raw)
            .map_err(|e| format!("failed to parse cases/3d_sphere_stl_re100.json: {e}"))?;
        let (engine, tel) = run_engine_3d_steps(&case, 600, prefer_gpu);
        let snap = engine.snapshot_3d();
        let cfg = LbmConfig3D::from_case(&case);
        let cell_area = (case.grid.ly / case.grid.ny as f64) * (case.grid.lz / case.grid.nz as f64);
        let surf = extract_surface_3d(
            &snap,
            case.grid.lx,
            case.grid.ly,
            case.grid.lz,
            cfg.u_inflow,
            (cfg.ref_area as f64 * cell_area) as f32,
        );
        let solid_cnt = snap.solid.iter().filter(|&&s| s != 0).count();
        let ok = !tel.diverged && solid_cnt > 100 && surf.cd > 0.3 && surf.cd < 3.0;
        let rec = VvBenchmarkResult {
            name: "3D Sphere STL (Re=100)".to_string(),
            grid: format!("{}x{}x{}", case.grid.nx, case.grid.ny, case.grid.nz),
            backend: engine.backend_label().to_string(),
            steps: tel.step,
            metric_name: "Cd".to_string(),
            measured: surf.cd,
            reference: 1.09,
            passed: ok,
            elapsed_ms: t0.elapsed().as_millis(),
        };
        println!(
            "| {} | {} | {} | {} | {} | {:.4} | {:.4} | {} |",
            rec.name, rec.grid, rec.backend, rec.steps, rec.metric_name, rec.measured, rec.reference,
            if rec.passed { "PASS" } else { "FAIL" }
        );
        results.push(rec);
    }

    // 4. 3D Ahmed Body 25 deg (STL)
    {
        let t0 = Instant::now();
        let raw = fs::read_to_string("cases/3d_ahmed_25deg.json")
            .map_err(|e| format!("failed to read cases/3d_ahmed_25deg.json: {e}"))?;
        let case: CaseDocument = serde_json::from_str(&raw)
            .map_err(|e| format!("failed to parse cases/3d_ahmed_25deg.json: {e}"))?;
        let (engine, tel) = run_engine_3d_steps(&case, 600, prefer_gpu);
        let snap = engine.snapshot_3d();
        let cfg = LbmConfig3D::from_case(&case);
        let cell_area = (case.grid.ly / case.grid.ny as f64) * (case.grid.lz / case.grid.nz as f64);
        let surf = extract_surface_3d(
            &snap,
            case.grid.lx,
            case.grid.ly,
            case.grid.lz,
            cfg.u_inflow,
            (cfg.ref_area as f64 * cell_area) as f32,
        );
        let solid_cnt = snap.solid.iter().filter(|&&s| s != 0).count();
        let nx = snap.nx as usize;
        let ny = snap.ny as usize;
        let nz = snap.nz as usize;
        let wake_idx = ((nz / 2) * ny + (ny / 6)) * nx + ((nx * 2) / 3);
        let u_wake = snap.u[wake_idx];
        let ok = !tel.diverged && solid_cnt > 200 && surf.cd > 0.1 && u_wake < cfg.u_inflow;
        let rec = VvBenchmarkResult {
            name: "3D Ahmed Body 25 deg (STL)".to_string(),
            grid: format!("{}x{}x{}", case.grid.nx, case.grid.ny, case.grid.nz),
            backend: engine.backend_label().to_string(),
            steps: tel.step,
            metric_name: "Cd".to_string(),
            measured: surf.cd,
            reference: 0.285,
            passed: ok,
            elapsed_ms: t0.elapsed().as_millis(),
        };
        println!(
            "| {} | {} | {} | {} | {} | {:.4} | {:.4} | {} |",
            rec.name, rec.grid, rec.backend, rec.steps, rec.metric_name, rec.measured, rec.reference,
            if rec.passed { "PASS" } else { "FAIL" }
        );
        results.push(rec);
    }

    let out_json = serde_json::to_string_pretty(&results)
        .map_err(|e| format!("failed to serialize vv_results_3d.json: {e}"))?;
    fs::write(out_dir.join("vv_results_3d.json"), format!("{out_json}\n"))
        .map_err(|e| format!("failed to write vv_results_3d.json: {e}"))?;

    if results.iter().all(|r| r.passed) {
        Ok(())
    } else {
        Err("one or more 3D V&V benchmarks failed".to_string())
    }
}

#[derive(Debug, Serialize)]
struct SodProfile {
    nx: u32,
    time: f64,
    steps: u64,
    x: Vec<f32>,
    rho: Vec<f32>,
    u: Vec<f32>,
    p: Vec<f32>,
}

fn cmd_sod_tube(out_dir: &Path) -> Result<(), String> {
    fs::create_dir_all(out_dir)
        .map_err(|e| format!("failed to create {}: {e}", out_dir.display()))?;
    let nx = 128u32;
    let ny = 4u32;
    let nz = 4u32;
    let cfg = CompressibleConfig3D {
        nx,
        ny,
        nz,
        lx: 1.0,
        ly: 0.1,
        lz: 0.1,
        mach: 1.0,
        gamma: 1.4,
        cfl: 0.4,
        bc: CompressibleBc::ShockTube,
        solid_mask: vec![0; (nx * ny * nz) as usize],
        ref_area_phys: 0.01,
    };
    let mut solver = CompressibleSolver3D::new(cfg);
    solver.init_sod_shock_tube();
    while solver.time < 0.20 && !solver.diverged {
        let dt = solver.compute_dt().min((0.20 - solver.time) as f32 + 1e-6);
        solver.step_dt(dt);
    }
    if solver.diverged {
        return Err("sod shock tube diverged".to_string());
    }
    let snap = solver.snapshot_3d();
    let y_mid = (ny / 2) as usize;
    let z_mid = (nz / 2) as usize;
    let mut x_vec = Vec::with_capacity(nx as usize);
    let mut rho_vec = Vec::with_capacity(nx as usize);
    let mut u_vec = Vec::with_capacity(nx as usize);
    let mut p_vec = Vec::with_capacity(nx as usize);
    for xi in 0..nx as usize {
        let idx = (z_mid * ny as usize + y_mid) * nx as usize + xi;
        x_vec.push((xi as f32 + 0.5) / nx as f32);
        rho_vec.push(snap.rho[idx]);
        u_vec.push(snap.u[idx]);
        p_vec.push(snap.pressure[idx]);
    }
    let profile = SodProfile {
        nx,
        time: solver.time,
        steps: solver.step,
        x: x_vec,
        rho: rho_vec,
        u: u_vec,
        p: p_vec,
    };
    let json = serde_json::to_string_pretty(&profile)
        .map_err(|e| format!("failed to serialize sod_profile.json: {e}"))?;
    fs::write(out_dir.join("sod_profile.json"), format!("{json}\n"))
        .map_err(|e| format!("failed to write sod_profile.json: {e}"))?;
    println!(
        "Completed Sod shock tube (nx={}, steps={}, t={:.4}) -> {}",
        nx,
        solver.step,
        solver.time,
        out_dir.display()
    );
    Ok(())
}

fn main() {
    let cmd = match parse_args(env::args()) {
        Ok(c) => c,
        Err(msg) => {
            eprintln!("Error: {msg}");
            eprintln!("Run 'vortex --help' for usage.");
            process::exit(2);
        }
    };

    let result = match cmd {
        Command::Help => {
            print_help();
            Ok(())
        }
        Command::Validate => cmd_validate(),
        Command::Vv3D {
            prefer_gpu,
            out_dir,
        } => cmd_vv_3d(prefer_gpu, &out_dir),
        Command::SodTube { out_dir } => cmd_sod_tube(&out_dir),
        Command::InitCase { preset, out_path } => cmd_init_case(&preset, &out_path),
        Command::Run {
            case_path,
            steps,
            prefer_gpu,
            out_dir,
            avg_from,
        } => cmd_run(&case_path, steps, prefer_gpu, out_dir, avg_from),
        Command::Thermal {
            case_path,
            steps,
            prefer_gpu,
            out_dir,
        } => cmd_thermal(&case_path, steps, prefer_gpu, out_dir),
        Command::Cht {
            config_path,
            out_dir,
        } => vortex_lbm::cht::run_cht(
            config_path.to_string_lossy().as_ref(),
            out_dir.as_ref().map(|p| p.to_string_lossy()).as_deref(),
        ),
        Command::Steady { config_path } => vortex_lbm::steady::run_steady(
            config_path.to_string_lossy().as_ref(),
        ),
    };

    if let Err(err) = result {
        eprintln!("Error: {err}");
        process::exit(1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_validate_and_help() {
        let cmd = parse_args(["vortex", "validate"].map(str::to_string)).unwrap();
        assert_eq!(cmd, Command::Validate);

        let help = parse_args(["vortex", "--help"].map(str::to_string)).unwrap();
        assert_eq!(help, Command::Help);
    }

    #[test]
    fn parses_init_case_and_run_flags() {
        let init = parse_args(
            ["vortex", "init-case", "cavity", "cases/cav.json"].map(str::to_string),
        )
        .unwrap();
        assert_eq!(
            init,
            Command::InitCase {
                preset: "cavity".to_string(),
                out_path: PathBuf::from("cases/cav.json"),
            }
        );

        let run = parse_args(
            [
                "vortex",
                "run",
                "cases/cav.json",
                "--steps",
                "500",
                "--cpu",
                "--out",
                "out_dir",
            ]
            .map(str::to_string),
        )
        .unwrap();
        assert_eq!(
            run,
            Command::Run {
                case_path: PathBuf::from("cases/cav.json"),
                steps: 500,
                prefer_gpu: false,
                out_dir: Some(PathBuf::from("out_dir")),
                avg_from: 0,
            }
        );
    }

    #[test]
    fn vtk_formatter_matches_dimensions_and_point_count() {
        let snap = FieldSnapshot {
            nx: 3,
            ny: 2,
            step: 10,
            u: vec![0.1; 6],
            v: vec![0.2; 6],
            speed: vec![0.2236; 6],
            rho: vec![1.0; 6],
            pressure: vec![0.0; 6],
            vorticity: vec![0.0; 6],
            solid: vec![0; 6],
        };

        let vtk = format_vtk_structured_points(&snap);
        assert!(vtk.contains("DATASET STRUCTURED_POINTS"));
        assert!(vtk.contains("DIMENSIONS 3 2 1"));
        assert!(vtk.contains("POINT_DATA 6"));
        assert!(vtk.contains("VECTORS velocity float"));
        assert!(vtk.contains("SCALARS speed float 1"));
        assert!(vtk.contains("SCALARS solid int 1"));
    }

    #[test]
    fn vtk_3d_formatter_matches_dimensions_and_point_count() {
        let snap = FieldSnapshot3D {
            nx: 3,
            ny: 2,
            nz: 4,
            step: 5,
            u: vec![0.1; 24],
            v: vec![0.2; 24],
            w: vec![0.3; 24],
            speed: vec![0.374; 24],
            rho: vec![1.0; 24],
            pressure: vec![0.0; 24],
            solid: vec![0; 24],
        };

        let vtk = format_vtk_structured_points_3d(&snap);
        assert!(vtk.contains("DATASET STRUCTURED_POINTS"));
        assert!(vtk.contains("DIMENSIONS 3 2 4"));
        assert!(vtk.contains("POINT_DATA 24"));
        assert!(vtk.contains("VECTORS velocity float"));
        assert!(vtk.contains("SCALARS speed float 1"));
        assert!(vtk.contains("SCALARS solid int 1"));
    }

    #[test]
    fn parses_vv_3d_flags_and_formats_surface_vtk() {
        let cmd = parse_args(
            ["vortex", "vv-3d", "--cpu", "--out", "out_vv"].map(str::to_string),
        )
        .unwrap();
        assert_eq!(
            cmd,
            Command::Vv3D {
                prefer_gpu: false,
                out_dir: PathBuf::from("out_vv"),
            }
        );

        let surf = SurfaceField3D {
            step: 10,
            p_inf: 0.0,
            q_inf: 0.0018,
            cd: 1.05,
            cl: 0.01,
            cz: 0.0,
            samples: vec![vortex_ir::SurfaceSample3D {
                x: 0.5,
                y: 0.5,
                z: 0.5,
                nx: -1.0,
                ny: 0.0,
                nz: 0.0,
                area: 0.01,
                pressure: 0.001,
                cp: 0.55,
            }],
        };
        let vtk = format_surface_vtk_3d(&surf);
        assert!(vtk.contains("DATASET POLYDATA"));
        assert!(vtk.contains("POINTS 1 float"));
        assert!(vtk.contains("SCALARS cp float 1"));
    }
}


fn write_thermal_2d_bin(path: &Path, snap: &ThermalSnapshot2D) -> Result<(), String> {
    use std::io::Write;
    let file = fs::File::create(path)
        .map_err(|e| format!("failed to create {}: {e}", path.display()))?;
    let mut w = std::io::BufWriter::new(file);
    w.write_all(b"T2D1").map_err(|e| e.to_string())?;
    w.write_all(&snap.nx.to_le_bytes()).map_err(|e| e.to_string())?;
    w.write_all(&snap.ny.to_le_bytes()).map_err(|e| e.to_string())?;
    w.write_all(&snap.step.to_le_bytes()).map_err(|e| e.to_string())?;
    for slice in [&snap.u, &snap.v, &snap.theta] {
        for &val in slice {
            w.write_all(&val.to_le_bytes()).map_err(|e| e.to_string())?;
        }
    }
    w.write_all(&snap.solid).map_err(|e| e.to_string())?;
    w.flush().map_err(|e| e.to_string())?;
    Ok(())
}

fn cmd_thermal(
    case_path: &Path,
    steps: u32,
    prefer_gpu: bool,
    out_dir: Option<PathBuf>,
) -> Result<(), String> {
    let raw = fs::read_to_string(case_path)
        .map_err(|e| format!("failed to read {}: {e}", case_path.display()))?;
    let case: CaseDocument = serde_json::from_str(&raw)
        .map_err(|e| format!("failed to parse {}: {e}", case_path.display()))?;
    if case.dimension != Dimension::D2 {
        return Err("vortex thermal currently supports Dimension::D2 cases".to_string());
    }
    let cfg = ThermalConfig2D::from_case(&case)?;
    let target_dir = out_dir.unwrap_or_else(|| PathBuf::from("output").join(safe_case_token(&case.id)));
    fs::create_dir_all(&target_dir)
        .map_err(|e| format!("failed to create {}: {e}", target_dir.display()))?;
    let start = Instant::now();
    let (mut snap, backend): (ThermalSnapshot2D, String) = if prefer_gpu {
        if let Some(mut gpu) = GpuThermalSolver2D::try_new(cfg.clone()) {
            let backend = gpu.backend_label().to_string();
            let mut remaining = steps;
            let mut last = gpu.snapshot();
            while remaining > 0 {
                let batch = remaining.min(250);
                last = gpu.step(batch);
                remaining -= batch;
                if gpu.diverged {
                    break;
                }
            }
            (last, backend)
        } else {
            let mut cpu = CpuThermalSolver2D::new(cfg.clone());
            let last = cpu.step(steps);
            (last, "CPU-THERMAL-2D (rayon, GPU declined)".to_string())
        }
    } else {
        let mut cpu = CpuThermalSolver2D::new(cfg.clone());
        let last = cpu.step(steps);
        (last, "CPU-THERMAL-2D (rayon)".to_string())
    };
    write_thermal_2d_bin(&target_dir.join("thermal_2d.bin"), &snap)?;
    let meta = serde_json::json!({
        "case_id": case.id,
        "case_name": case.name,
        "backend": backend,
        "nx": snap.nx,
        "ny": snap.ny,
        "dx_m": cfg.dx_m,
        "dt_s": cfg.dt_s,
        "tau": cfg.tau,
        "tau_t": cfg.tau_t,
        "buoyancy_y_lat": cfg.buoyancy_y,
        "u_inflow_lat": cfg.u_inflow,
        "u_phys": cfg.u_phys,
        "ambient_temp": cfg.ambient_temp,
        "wall_temp": cfg.wall_temp,
        "delta_t_ref": cfg.delta_t_ref,
        "axisymmetric": cfg.axisymmetric,
        "steps": snap.step,
        "max_speed": snap.max_speed,
        "max_theta": snap.max_theta,
        "residual": snap.residual,
        "diverged": false,
        "elapsed_ms": start.elapsed().as_millis() as u64
    });
    fs::write(target_dir.join("meta.json"), serde_json::to_string_pretty(&meta).unwrap())
        .map_err(|e| e.to_string())?;
    println!("Thermal 2D run complete: {} steps, backend {}, max_theta {:.4}, max_speed {:.4}",
        snap.step, meta["backend"], snap.max_theta, snap.max_speed);
    Ok(())
}
