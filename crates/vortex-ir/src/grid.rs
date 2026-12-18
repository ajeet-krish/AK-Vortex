//! Grid validation, quality presets and human-readable estimates.
//!
//! Ported from the legacy `cf-desktop/src/config/gridValidation.ts` and
//! `gridPresets.ts`, which are the specification for these rules. The memory
//! and runtime figures are the legacy tool's measured Apple M5 numbers and are
//! kept so estimates stay comparable across the two tools.

use serde::Serialize;

use crate::Dimension;

/// Bytes per LBM node: nine distributions in two buffers plus auxiliary arrays.
pub const BYTES_PER_NODE: u64 = 305;

/// Measured node-steps per second on an Apple M5 MacBook Pro.
pub const NODE_STEPS_PER_SEC: u64 = 1_000_000;

pub const GRID_MIN: u32 = 32;
pub const GRID_MAX: u32 = 4096;

const RAM_WARN_PERCENT: f64 = 50.0;
const RAM_DANGER_PERCENT: f64 = 80.0;
const CELL_COUNT_WARN: u64 = 2_000_000;
const CELL_COUNT_DANGER: u64 = 8_000_000;

/// Errors are hard blockers, warnings are advisory.
#[derive(Debug, Clone, PartialEq)]
pub struct GridValidation {
    pub errors: Vec<String>,
    pub warnings: Vec<String>,
    pub total_nodes: u64,
    pub estimated_memory_bytes: u64,
    pub estimated_runtime_sec: f64,
    pub ram_percent: f64,
}

impl GridValidation {
    pub fn is_valid(&self) -> bool {
        self.errors.is_empty()
    }
}

/// Validate grid dimensions and a step budget, and estimate memory and runtime.
/// `available_ram_bytes` is optional; RAM percentage warnings are skipped when it
/// is `None`.
pub fn validate_grid(
    nx: u32,
    ny: u32,
    max_steps: u64,
    available_ram_bytes: Option<u64>,
) -> GridValidation {
    let mut errors = Vec::new();
    let mut warnings = Vec::new();

    if nx < GRID_MIN || nx > GRID_MAX {
        errors.push(format!(
            "Grid width {nx} out of range [{GRID_MIN}, {GRID_MAX}]"
        ));
    }
    if ny < GRID_MIN || ny > GRID_MAX {
        errors.push(format!(
            "Grid height {ny} out of range [{GRID_MIN}, {GRID_MAX}]"
        ));
    }
    if max_steps < 1 || max_steps > 1_000_000 {
        errors.push(format!(
            "Step count {max_steps} out of range [1, 1,000,000]"
        ));
    }

    let total_nodes = u64::from(nx) * u64::from(ny);
    let estimated_memory_bytes = total_nodes * BYTES_PER_NODE;
    let estimated_runtime_sec = (total_nodes * max_steps) as f64 / NODE_STEPS_PER_SEC as f64;

    let mut ram_percent = 0.0;
    if let Some(available) = available_ram_bytes {
        if available > 0 {
            ram_percent = estimated_memory_bytes as f64 / available as f64 * 100.0;
            if ram_percent > RAM_DANGER_PERCENT {
                warnings.push(format!(
                    "High memory usage: {} ({ram_percent:.0} percent of available RAM). Simulation may be slow or fail.",
                    format_bytes(estimated_memory_bytes)
                ));
            } else if ram_percent > RAM_WARN_PERCENT {
                warnings.push(format!(
                    "Moderate memory usage: {} ({ram_percent:.0} percent of available RAM).",
                    format_bytes(estimated_memory_bytes)
                ));
            }
        }
    }

    if total_nodes > CELL_COUNT_DANGER {
        warnings.push(format!(
            "Very large grid: {:.1}M cells. Simulation will take {}. Consider reducing resolution.",
            total_nodes as f64 / 1e6,
            format_runtime(estimated_runtime_sec)
        ));
    } else if total_nodes > CELL_COUNT_WARN {
        warnings.push(format!(
            "Large grid: {:.1}M cells. Estimated runtime: {}.",
            total_nodes as f64 / 1e6,
            format_runtime(estimated_runtime_sec)
        ));
    }

    let aspect = nx as f64 / ny as f64;
    if aspect > 10.0 || aspect < 0.1 {
        warnings.push(format!(
            "Extreme aspect ratio {aspect:.1}:1 may cause numerical issues."
        ));
    }

    GridValidation {
        errors,
        warnings,
        total_nodes,
        estimated_memory_bytes,
        estimated_runtime_sec,
        ram_percent,
    }
}

/// Quality levels multiply the case's own base grid. The legacy tool scaled
/// per-case base dimensions; here the case already carries its validated base
/// grid, so a preset only refines or coarsens it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum QualityLevel {
    Draft,
    Standard,
    High,
    Ultra,
}

impl QualityLevel {
    pub const ALL: [QualityLevel; 4] = [
        QualityLevel::Draft,
        QualityLevel::Standard,
        QualityLevel::High,
        QualityLevel::Ultra,
    ];

    pub fn scale(&self) -> f64 {
        match self {
            QualityLevel::Draft => 0.5,
            QualityLevel::Standard => 1.0,
            QualityLevel::High => 2.0,
            QualityLevel::Ultra => 3.0,
        }
    }

    pub fn label(&self) -> &'static str {
        match self {
            QualityLevel::Draft => "Draft",
            QualityLevel::Standard => "Standard",
            QualityLevel::High => "High",
            QualityLevel::Ultra => "Ultra",
        }
    }

    pub fn description(&self) -> &'static str {
        match self {
            QualityLevel::Draft => "Fast preview",
            QualityLevel::Standard => "Balanced accuracy",
            QualityLevel::High => "Publication quality",
            QualityLevel::Ultra => "Maximum fidelity",
        }
    }
}

/// Apply a quality level to a base grid: scale, round to a multiple of 16 for
/// cache alignment, then clamp to the solver bounds.
pub fn grid_for_quality(base_nx: u32, base_ny: u32, quality: QualityLevel) -> (u32, u32) {
    let scale = quality.scale();
    let nx = round_to_16((base_nx as f64 * scale).round() as u64);
    let ny = round_to_16((base_ny as f64 * scale).round() as u64);
    (clamp_dim(nx), clamp_dim(ny))
}

/// Recompute the other dimension from one side while holding an aspect ratio.
/// Returns the input unchanged when `aspect_ratio` is `None`.
pub fn maintain_aspect(value: u32, aspect_ratio: Option<f64>) -> u32 {
    match aspect_ratio {
        Some(ar) if ar > 0.0 => {
            let other = (value as f64 / ar).round() as u64;
            clamp_dim(round_to_16(other))
        }
        _ => clamp_dim(value),
    }
}

fn round_to_16(value: u64) -> u32 {
    (((value + 8) / 16) * 16) as u32
}

fn clamp_dim(value: u32) -> u32 {
    value.clamp(GRID_MIN, GRID_MAX)
}

/// Human-readable byte count, matching the legacy formatter.
pub fn format_bytes(bytes: u64) -> String {
    const KB: u64 = 1024;
    const MB: u64 = 1024 * 1024;
    const GB: u64 = 1024 * 1024 * 1024;
    if bytes < KB {
        format!("{bytes} B")
    } else if bytes < MB {
        format!("{} KB", bytes / KB)
    } else if bytes < GB {
        format!("{} MB", bytes / MB)
    } else {
        format!("{:.1} GB", bytes as f64 / GB as f64)
    }
}

/// Human-readable duration, matching the legacy formatter.
pub fn format_runtime(seconds: f64) -> String {
    if seconds < 1.0 {
        "< 1 sec".to_string()
    } else if seconds < 60.0 {
        format!("~{} sec", seconds.round() as u64)
    } else if seconds < 3600.0 {
        let mins = (seconds / 60.0).floor() as u64;
        let secs = (seconds % 60.0).round() as u64;
        if secs > 0 {
            format!("~{mins} min {secs} sec")
        } else {
            format!("~{mins} min")
        }
    } else {
        let hours = seconds / 3600.0;
        let hrs = hours.floor() as u64;
        let mins = ((hours % 1.0) * 60.0).round() as u64;
        if mins > 0 {
            format!("~{hrs} hr {mins} min")
        } else {
            format!("~{hrs} hr")
        }
    }
}

/// Solver backend category used by the resource estimator.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum EstimateBackend {
    GpuLbm,
    CpuLbm,
    GpuThermal,
    CpuThermal,
    CompressibleFvm,
}

impl EstimateBackend {
    pub fn label(&self) -> &'static str {
        match self {
            EstimateBackend::GpuLbm => "gpu_lbm",
            EstimateBackend::CpuLbm => "cpu_lbm",
            EstimateBackend::GpuThermal => "gpu_thermal",
            EstimateBackend::CpuThermal => "cpu_thermal",
            EstimateBackend::CompressibleFvm => "compressible_fvm",
        }
    }

    pub fn is_gpu(&self) -> bool {
        matches!(self, EstimateBackend::GpuLbm | EstimateBackend::GpuThermal)
    }
}

/// Fixed driver and runtime overhead that does not scale with the grid.
/// The GPU figure is the observed wgpu/Metal working set of a small device
/// plus the serialization buffers a run produces.
pub const GPU_FIXED_OVERHEAD_BYTES: u64 = 128 * 1024 * 1024;
pub const CPU_FIXED_OVERHEAD_BYTES: u64 = 8 * 1024 * 1024;

/// Peak memory estimate for one solver instance.
///
/// `bytes_per_node` covers every per-node allocation, including the host
/// initialization copies that exist only during solver construction and the
/// snapshot buffers materialized when telemetry is read. `estimated_bytes` is
/// the peak to compare against the memory budget.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct ResourceEstimate {
    pub nx: u32,
    pub ny: u32,
    pub nz: u32,
    pub cells: u64,
    pub dimension: u8,
    pub thermal: bool,
    pub backend: EstimateBackend,
    pub bytes_per_node: u64,
    pub fixed_overhead_bytes: u64,
    pub estimated_bytes: u64,
}

/// Per-node bytes for the 3D D3Q19 GPU solver, derived from the allocations in
/// `GpuLbmSolver3D::try_new` and the per-step telemetry snapshot:
/// two 19-direction f32 buffers (152), solid mask (4), bouzidi_q (4), macro
/// buffer and staging copy (32), host mask and q (5), prev_speed (4),
/// last_macro (16), one-time host init_f and solid_u32 (80), telemetry
/// snapshot vectors (24). Thermal D3Q7 adds two g buffers (56), theta and its
/// staging copy (8), and host init/read buffers (36).
pub const GPU_3D_BYTES_PER_NODE: u64 = 321;
pub const GPU_3D_THERMAL_BYTES_PER_NODE: u64 = 100;

/// 2D D2Q9 GPU solver: two 9-direction buffers (72), solid (4), macro and
/// staging (32), prev_speed (4), last_macro (16), host mask/init/solid copy
/// (41), telemetry snapshot (29). Thermal adds f/g (112), solid (4), macro and
/// staging (32), host arrays and snapshot (74).
pub const GPU_2D_BYTES_PER_NODE: u64 = 198;
pub const GPU_2D_THERMAL_BYTES_PER_NODE: u64 = 242;

/// 2D CPU solver: f and f_next (72), macros and prev_speed (16), mask (1),
/// snapshot vectors (25).
pub const CPU_2D_BYTES_PER_NODE: u64 = 114;

/// 3D CPU solver: f and f_next (152), macros and prev_speed (24), mask and
/// bouzidi_q (5), snapshot vectors (25).
pub const CPU_3D_BYTES_PER_NODE: u64 = 206;

/// Compressible FVM solver: three conservative state arrays of five f32 (60),
/// prev_speed (4), mask (1). Rounded up for scratch buffers.
pub const COMPRESSIBLE_BYTES_PER_NODE: u64 = 72;

/// Estimate peak memory for one solver instance. No allocation is performed.
pub fn estimate_resources(
    nx: u32,
    ny: u32,
    nz: u32,
    dimension: Dimension,
    thermal: bool,
    backend: EstimateBackend,
) -> ResourceEstimate {
    let cells = u64::from(nx) * u64::from(ny) * u64::from(nz.max(1));
    let (bytes_per_node, fixed_overhead_bytes) = match backend {
        EstimateBackend::GpuLbm => {
            let base = match dimension {
                Dimension::D2 => GPU_2D_BYTES_PER_NODE,
                Dimension::D3 => {
                    GPU_3D_BYTES_PER_NODE
                        + if thermal {
                            GPU_3D_THERMAL_BYTES_PER_NODE
                        } else {
                            0
                        }
                }
            };
            (base, GPU_FIXED_OVERHEAD_BYTES)
        }
        EstimateBackend::GpuThermal => (GPU_2D_THERMAL_BYTES_PER_NODE, GPU_FIXED_OVERHEAD_BYTES),
        EstimateBackend::CpuLbm => {
            let base = match dimension {
                Dimension::D2 => CPU_2D_BYTES_PER_NODE,
                Dimension::D3 => CPU_3D_BYTES_PER_NODE,
            };
            (base, CPU_FIXED_OVERHEAD_BYTES)
        }
        EstimateBackend::CpuThermal => (CPU_2D_BYTES_PER_NODE + 10, CPU_FIXED_OVERHEAD_BYTES),
        EstimateBackend::CompressibleFvm => (COMPRESSIBLE_BYTES_PER_NODE, CPU_FIXED_OVERHEAD_BYTES),
    };
    let estimated_bytes = cells
        .saturating_mul(bytes_per_node)
        .saturating_add(fixed_overhead_bytes);
    ResourceEstimate {
        nx,
        ny,
        nz: nz.max(1),
        cells,
        dimension: match dimension {
            Dimension::D2 => 2,
            Dimension::D3 => 3,
        },
        thermal,
        backend,
        bytes_per_node,
        fixed_overhead_bytes,
        estimated_bytes,
    }
}

/// Largest grid dimension along x that keeps the other two dimensions and fits
/// `max_bytes`, or `None` if even a single row does not fit.
pub fn max_nx_with_shape(est: &ResourceEstimate, max_bytes: u64) -> Option<u32> {
    let usable = max_bytes.saturating_sub(est.fixed_overhead_bytes);
    let per_slice = est
        .bytes_per_node
        .saturating_mul(u64::from(est.ny) * u64::from(est.nz));
    if per_slice == 0 {
        return None;
    }
    let nx = (usable / per_slice).min(u64::from(GRID_MAX)) as u32;
    if nx == 0 {
        None
    } else {
        Some(nx)
    }
}

/// Scale the grid down uniformly until the estimate fits `max_bytes`.
/// Returns `None` when no grid of at least 16 cells per dimension fits.
pub fn fit_grid_to_budget(est: &ResourceEstimate, max_bytes: u64) -> Option<(u32, u32, u32)> {
    if est.estimated_bytes <= max_bytes {
        return Some((est.nx, est.ny, est.nz));
    }
    let usable = max_bytes.saturating_sub(est.fixed_overhead_bytes);
    if usable == 0 || est.bytes_per_node == 0 {
        return None;
    }
    let max_cells = usable / est.bytes_per_node;
    let cell_ratio = max_cells as f64 / est.cells.max(1) as f64;
    let scale = if est.dimension == 2 {
        cell_ratio.sqrt()
    } else {
        cell_ratio.cbrt()
    };
    let mut nx = ((est.nx as f64) * scale).floor() as u32;
    let mut ny = ((est.ny as f64) * scale).floor() as u32;
    let mut nz = if est.dimension == 3 {
        ((est.nz as f64) * scale).floor() as u32
    } else {
        1
    };
    nx = nx.max(16);
    ny = ny.max(16);
    nz = nz.max(16).min(est.nz);

    let fits = |a: u32, b: u32, c: u32| -> bool {
        let cells = u64::from(a) * u64::from(b) * u64::from(c);
        cells
            .saturating_mul(est.bytes_per_node)
            .saturating_add(est.fixed_overhead_bytes)
            <= max_bytes
    };
    // Shrink the largest dimension until the estimate is under budget.
    loop {
        if fits(nx, ny, nz) {
            return Some((nx, ny, nz));
        }
        if nx <= 16 && ny <= 16 && nz <= 16 {
            return None;
        }
        let mx = nx.max(ny).max(nz);
        if nx == mx && nx > 16 {
            nx -= 1;
        } else if ny == mx && ny > 16 {
            ny -= 1;
        } else if nz > 16 {
            nz -= 1;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn grid_out_of_range_is_an_error() {
        let v = validate_grid(16, 64, 100, None);
        assert!(!v.is_valid());
        assert!(v.errors[0].contains("Grid width"));

        let v = validate_grid(4096, 4096, 1_000_001, None);
        assert!(!v.is_valid());
        assert!(v.errors.iter().any(|e| e.contains("Step count")));
    }

    #[test]
    fn large_grid_warns_but_is_valid() {
        let v = validate_grid(4096, 4096, 1000, None);
        assert!(v.is_valid());
        assert!(!v.warnings.is_empty());
        assert!(v.warnings.iter().any(|w| w.contains("cells")));
    }

    #[test]
    fn ram_warning_needs_available_memory() {
        let v = validate_grid(4096, 4096, 1000, Some(1024 * 1024));
        assert!(v.warnings.iter().any(|w| w.contains("memory usage")));
        let v = validate_grid(4096, 4096, 1000, None);
        assert!(!v.warnings.iter().any(|w| w.contains("memory usage")));
    }

    #[test]
    fn quality_scales_rounds_and_clamps() {
        assert_eq!(grid_for_quality(100, 50, QualityLevel::Draft), (48, 32));
        assert_eq!(grid_for_quality(100, 50, QualityLevel::Standard), (96, 48));
        assert_eq!(grid_for_quality(100, 50, QualityLevel::Ultra), (304, 144));
        assert_eq!(
            grid_for_quality(4000, 4000, QualityLevel::Ultra),
            (4096, 4096)
        );
    }

    #[test]
    fn aspect_ratio_recomputation_rounds_to_16() {
        assert_eq!(maintain_aspect(800, Some(800.0 / 300.0)), 304);
        assert_eq!(maintain_aspect(128, None), 128);
    }

    #[test]
    fn formatters_match_legacy_output() {
        assert_eq!(format_bytes(512), "512 B");
        assert_eq!(format_bytes(2048), "2 KB");
        assert_eq!(format_bytes(5 * 1024 * 1024), "5 MB");
        assert_eq!(format_runtime(0.5), "< 1 sec");
        assert_eq!(format_runtime(45.0), "~45 sec");
        assert_eq!(format_runtime(125.0), "~2 min 5 sec");
    }
}
