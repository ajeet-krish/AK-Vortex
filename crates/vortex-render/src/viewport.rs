use vortex_ir::{CaseDocument, Colormap, FieldKind, FieldSnapshot, GeometryKind};

use crate::camera::OrbitCamera;
use crate::colormap::build_colormap_lut;

#[derive(Debug, Clone)]
pub struct RenderFrame {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

pub struct ViewportRenderer {
    gpu_backend: String,
    _device: Option<wgpu::Device>,
    _queue: Option<wgpu::Queue>,
}

impl ViewportRenderer {
    pub fn new() -> Self {
        let instance = wgpu::Instance::default();
        let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::HighPerformance,
            compatible_surface: None,
            force_fallback_adapter: false,
        }));

        if let Some(adapter) = adapter {
            let info = adapter.get_info();
            let backend_label = format!("{:?} ({})", info.backend, info.name);
            let device_res = pollster::block_on(adapter.request_device(
                &wgpu::DeviceDescriptor {
                    label: Some("ak-vortex-viewport-device"),
                    required_features: wgpu::Features::empty(),
                    required_limits: wgpu::Limits::default(),
                    memory_hints: wgpu::MemoryHints::Performance,
                },
                None,
            ));
            if let Ok((device, queue)) = device_res {
                return Self {
                    gpu_backend: backend_label,
                    _device: Some(device),
                    _queue: Some(queue),
                };
            }
        }

        Self {
            gpu_backend: "CPU Fallback".to_string(),
            _device: None,
            _queue: None,
        }
    }

    pub fn backend_name(&self) -> &str {
        &self.gpu_backend
    }

    pub fn render_case(
        &self,
        case: &CaseDocument,
        field: FieldKind,
        colormap: Colormap,
        camera: &OrbitCamera,
        phase: f32,
        width: u32,
        height: u32,
    ) -> RenderFrame {
        let w = width.max(64);
        let h = height.max(64);
        let mut rgba = vec![0u8; (w * h * 4) as usize];
        let lut = build_colormap_lut(colormap);

        let bg = [0x1Eu8, 0x22u8, 0x2Au8, 255u8];
        let grid_minor = [0x24u8, 0x29u8, 0x33u8, 255u8];
        let grid_major = [0x2Eu8, 0x35u8, 0x43u8, 255u8];
        let solid_fill = [0x14u8, 0x17u8, 0x1Du8, 255u8];
        let solid_edge = [0x8Bu8, 0x94u8, 0x9Eu8, 255u8];

        let domain_aspect = (case.grid.lx / case.grid.ly.max(0.01)) as f32;
        let view_aspect = (w as f32) / (h as f32);

        let (dom_w, dom_h) = if view_aspect > domain_aspect {
            let dh = 0.78 * camera.zoom_2d;
            (dh * domain_aspect / view_aspect, dh)
        } else {
            let dw = 0.84 * camera.zoom_2d;
            (dw, dw * view_aspect / domain_aspect)
        };

        let cx = 0.5 + camera.pan_offset[0] * 0.001;
        let cy = 0.5 + camera.pan_offset[1] * 0.001;
        let x0 = cx - dom_w * 0.5;
        let x1 = cx + dom_w * 0.5;
        let y0 = cy - dom_h * 0.5;
        let y1 = cy + dom_h * 0.5;

        for py in 0..h {
            let ny = (py as f32) / (h as f32);
            for px in 0..w {
                let nx = (px as f32) / (w as f32);
                let idx = ((py * w + px) * 4) as usize;

                if nx < x0 || nx > x1 || ny < y0 || ny > y1 {
                    let gx = (px % 48) == 0;
                    let gy = (py % 48) == 0;
                    let gmx = (px % 192) == 0;
                    let gmy = (py % 192) == 0;
                    let c = if gmx || gmy {
                        grid_major
                    } else if gx || gy {
                        grid_minor
                    } else {
                        bg
                    };
                    rgba[idx..idx + 4].copy_from_slice(&c);
                    continue;
                }

                // Normalized domain coordinates u, v in [0, 1]
                let u = ((nx - x0) / dom_w).clamp(0.0, 1.0);
                let v = ((ny - y0) / dom_h).clamp(0.0, 1.0);
                let px_dom = u * (case.grid.lx as f32);
                let py_dom = (1.0 - v) * (case.grid.ly as f32);

                // Check obstacle mask
                let mut inside_solid = false;
                let mut near_edge = false;
                for ent in &case.geometry {
                    if !ent.visible {
                        continue;
                    }
                    match &ent.kind {
                        GeometryKind::Circle { center, radius } => {
                            let dx = px_dom - (center.x as f32);
                            let dy = py_dom - (center.y as f32);
                            let r = *radius as f32;
                            let d = (dx * dx + dy * dy).sqrt();
                            if d <= r {
                                inside_solid = true;
                            } else if (d - r).abs() < 0.008 {
                                near_edge = true;
                            }
                        }
                        GeometryKind::Rectangle {
                            origin,
                            width,
                            height,
                        } => {
                            let ox = origin.x as f32;
                            let oy = origin.y as f32;
                            let rw = *width as f32;
                            let rh = *height as f32;
                            if px_dom >= ox && px_dom <= ox + rw && py_dom >= oy && py_dom <= oy + rh
                            {
                                inside_solid = true;
                            }
                        }
                        GeometryKind::Polygon { points } if points.len() >= 3 => {
                            if point_in_poly(px_dom, py_dom, points) {
                                inside_solid = true;
                            }
                        }
                        _ => {}
                    }
                }

                if inside_solid {
                    rgba[idx..idx + 4].copy_from_slice(&solid_fill);
                    continue;
                }
                if near_edge {
                    rgba[idx..idx + 4].copy_from_slice(&solid_edge);
                    continue;
                }

                let scalar = eval_preview_field(case, field, u, v, phase);
                let lut_idx = ((scalar.clamp(0.0, 1.0)) * 255.0).round() as usize;
                let mut color = lut[lut_idx.min(255)];

                // Subtle CAD border around active domain
                if u < 0.003 || u > 0.997 || v < 0.004 || v > 0.996 {
                    color = [0x3Au8, 0x44u8, 0x56u8, 255u8];
                }
                rgba[idx..idx + 4].copy_from_slice(&color);
            }
        }

        RenderFrame {
            width: w,
            height: h,
            rgba,
        }
    }

    pub fn render_snapshot(
        &self,
        snapshot: &FieldSnapshot,
        field: FieldKind,
        colormap: Colormap,
        camera: &OrbitCamera,
        width: u32,
        height: u32,
    ) -> (RenderFrame, f32, f32) {
        let w = width.max(64);
        let h = height.max(64);
        let mut rgba = vec![0u8; (w * h * 4) as usize];
        let lut = build_colormap_lut(colormap);

        let bg = [0x1Eu8, 0x22u8, 0x2Au8, 255u8];
        let grid_minor = [0x24u8, 0x29u8, 0x33u8, 255u8];
        let grid_major = [0x2Eu8, 0x35u8, 0x43u8, 255u8];
        let solid_fill = [0x14u8, 0x17u8, 0x1Du8, 255u8];
        let solid_edge = [0x8Bu8, 0x94u8, 0x9Eu8, 255u8];

        let scalars = snapshot.scalar_slice(field);
        let mut min_val = f32::INFINITY;
        let mut max_val = f32::NEG_INFINITY;
        for (i, &val) in scalars.iter().enumerate() {
            if snapshot.solid.get(i).copied().unwrap_or(0) == 0 && val.is_finite() {
                if val < min_val {
                    min_val = val;
                }
                if val > max_val {
                    max_val = val;
                }
            }
        }
        if !min_val.is_finite() || !max_val.is_finite() {
            min_val = 0.0;
            max_val = 1.0;
        }
        if matches!(colormap, Colormap::RdBu)
            || matches!(field, FieldKind::Vorticity | FieldKind::Pressure)
        {
            let max_abs = min_val.abs().max(max_val.abs()).max(1e-5);
            min_val = -max_abs;
            max_val = max_abs;
        } else {
            min_val = 0.0;
            max_val = max_val.max(1e-4);
        }
        let inv_span = 1.0 / (max_val - min_val).max(1e-6);

        let snx = snapshot.nx.max(1);
        let sny = snapshot.ny.max(1);
        let domain_aspect = (snx as f32) / (sny as f32);
        let view_aspect = (w as f32) / (h as f32);

        let (dom_w, dom_h) = if view_aspect > domain_aspect {
            let dh = 0.78 * camera.zoom_2d;
            (dh * domain_aspect / view_aspect, dh)
        } else {
            let dw = 0.84 * camera.zoom_2d;
            (dw, dw * view_aspect / domain_aspect)
        };

        let cx = 0.5 + camera.pan_offset[0] * 0.001;
        let cy = 0.5 + camera.pan_offset[1] * 0.001;
        let x0 = cx - dom_w * 0.5;
        let x1 = cx + dom_w * 0.5;
        let y0 = cy - dom_h * 0.5;
        let y1 = cy + dom_h * 0.5;

        for py in 0..h {
            let ny = (py as f32) / (h as f32);
            for px in 0..w {
                let nx = (px as f32) / (w as f32);
                let idx = ((py * w + px) * 4) as usize;

                if nx < x0 || nx > x1 || ny < y0 || ny > y1 {
                    let gx = (px % 48) == 0;
                    let gy = (py % 48) == 0;
                    let gmx = (px % 192) == 0;
                    let gmy = (py % 192) == 0;
                    let c = if gmx || gmy {
                        grid_major
                    } else if gx || gy {
                        grid_minor
                    } else {
                        bg
                    };
                    rgba[idx..idx + 4].copy_from_slice(&c);
                    continue;
                }

                let u = ((nx - x0) / dom_w).clamp(0.0, 0.9999);
                let v = (1.0 - (ny - y0) / dom_h).clamp(0.0, 0.9999);
                let gx = ((u * (snx as f32)) as u32).min(snx - 1);
                let gy = ((v * (sny as f32)) as u32).min(sny - 1);
                let cell = (gy * snx + gx) as usize;

                if snapshot.solid.get(cell).copied().unwrap_or(0) != 0 {
                    // Check 4-neighbors to highlight solid boundary
                    let is_edge = (gx > 0 && snapshot.solid[(gy * snx + gx - 1) as usize] == 0)
                        || (gx + 1 < snx && snapshot.solid[(gy * snx + gx + 1) as usize] == 0)
                        || (gy > 0 && snapshot.solid[((gy - 1) * snx + gx) as usize] == 0)
                        || (gy + 1 < sny && snapshot.solid[((gy + 1) * snx + gx) as usize] == 0);
                    rgba[idx..idx + 4].copy_from_slice(if is_edge { &solid_edge } else { &solid_fill });
                    continue;
                }

                let val = scalars.get(cell).copied().unwrap_or(0.0);
                let norm = ((val - min_val) * inv_span).clamp(0.0, 1.0);
                let lut_idx = (norm * 255.0).round() as usize;
                let mut color = lut[lut_idx.min(255)];
                if u < 0.003 || u > 0.997 || v < 0.004 || v > 0.996 {
                    color = [0x3Au8, 0x44u8, 0x56u8, 255u8];
                }
                rgba[idx..idx + 4].copy_from_slice(&color);
            }
        }

        (
            RenderFrame {
                width: w,
                height: h,
                rgba,
            },
            min_val,
            max_val,
        )
    }
}

impl Default for ViewportRenderer {
    fn default() -> Self {
        Self::new()
    }
}

fn eval_preview_field(
    case: &CaseDocument,
    field: FieldKind,
    u: f32,
    v: f32,
    phase: f32,
) -> f32 {
    let base = if case.id.contains("cavity") {
        let dx = u - 0.52;
        let dy = v - 0.38;
        let r = (dx * dx + dy * dy).sqrt();
        let lid_shear = (-v * 9.0).exp() * 0.85;
        let core = (1.0 - (r * 2.2).min(1.0)) * 0.68 + 0.08 * (phase + r * 6.0).sin().abs();
        (lid_shear + core * 0.7).clamp(0.0, 1.0)
    } else if case.id.contains("nozzle") {
        let plume_y = (v - 0.5).abs();
        let shock_wave = ((u - 0.35) * 18.0 - phase).cos() * 0.14;
        let jet = (-(plume_y * plume_y) / (0.045 + 0.04 * u)).exp();
        let shock_ring = (-((u - 0.32 - 0.04 * plume_y) * 26.0).powi(2)).exp() * 0.45;
        (jet * (0.72 + shock_wave) + shock_ring).clamp(0.0, 1.0)
    } else {
        // Karman vortex street behind cylinder
        let wake_x = (u - 0.25).max(0.0);
        let street = (wake_x * 22.0 - phase).sin() * (-(v - 0.5).powi(2) / (0.015 + 0.03 * wake_x)).exp();
        let deficit = (-(v - 0.5).powi(2) / (0.012 + 0.025 * wake_x)).exp() * (wake_x > 0.0) as i32 as f32;
        let speed = 0.62 - 0.36 * deficit + 0.24 * street.abs();
        speed.clamp(0.0, 1.0)
    };

    match field {
        FieldKind::VelocityMag | FieldKind::Mach | FieldKind::Temperature | FieldKind::Scalar => base,
        FieldKind::Vorticity => (0.5 + 0.48 * ((u * 20.0 - phase).sin() * (v * 14.0).cos())).clamp(0.0, 1.0),
        FieldKind::Pressure => (0.5 + 0.42 * ((0.25 - u) * 3.0).tanh()).clamp(0.0, 1.0),
    }
}

fn point_in_poly(x: f32, y: f32, pts: &[vortex_ir::Point2]) -> bool {
    let mut inside = false;
    let mut j = pts.len() - 1;
    for i in 0..pts.len() {
        let xi = pts[i].x as f32;
        let yi = pts[i].y as f32;
        let xj = pts[j].x as f32;
        let yj = pts[j].y as f32;
        let intersect = ((yi > y) != (yj > y))
            && (x < (xj - xi) * (y - yi) / ((yj - yi).abs().max(1e-6) * (yj - yi).signum()) + xi);
        if intersect {
            inside = !inside;
        }
        j = i;
    }
    inside
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn renderer_produces_valid_rgba_frame() {
        let renderer = ViewportRenderer::new();
        let case = CaseDocument::cylinder_re100();
        let cam = OrbitCamera::default();
        let frame = renderer.render_case(
            &case,
            FieldKind::VelocityMag,
            Colormap::Turbo,
            &cam,
            0.0,
            320,
            180,
        );
        assert_eq!(frame.width, 320);
        assert_eq!(frame.height, 180);
        assert_eq!(frame.rgba.len(), 320 * 180 * 4);
        assert!(!renderer.backend_name().is_empty());
    }

    #[test]
    fn renderer_renders_field_snapshot_with_finite_bounds() {
        let renderer = ViewportRenderer::new();
        let snap = FieldSnapshot {
            nx: 16,
            ny: 8,
            step: 10,
            u: vec![0.05; 128],
            v: vec![0.0; 128],
            speed: vec![0.05; 128],
            rho: vec![1.0; 128],
            pressure: vec![0.0; 128],
            vorticity: vec![0.01; 128],
            solid: vec![0; 128],
        };
        let cam = OrbitCamera::default();
        let (frame, min_v, max_v) =
            renderer.render_snapshot(&snap, FieldKind::VelocityMag, Colormap::Turbo, &cam, 160, 90);
        assert_eq!(frame.rgba.len(), 160 * 90 * 4);
        assert!(min_v.is_finite() && max_v.is_finite());
        assert!(max_v >= min_v);
    }
}
