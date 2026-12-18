//! Lightweight GPU adapter probe for diagnostics (`vortex info`).
//!
//! This requests an adapter to read its name and backend but never creates a
//! device or allocates solver buffers, so it is safe to call before a run.

use serde::Serialize;

/// Adapter identity reported by wgpu.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct AdapterProbe {
    pub name: String,
    pub backend: String,
    pub device_type: String,
    pub low_power: bool,
}

/// Probe the default adapter. `low_power` selects the power preference a
/// polite budget would use.
pub fn probe_adapter(low_power: bool) -> Option<AdapterProbe> {
    let instance = wgpu::Instance::default();
    let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
        power_preference: if low_power {
            wgpu::PowerPreference::LowPower
        } else {
            wgpu::PowerPreference::HighPerformance
        },
        compatible_surface: None,
        force_fallback_adapter: false,
    }))?;
    let info = adapter.get_info();
    Some(AdapterProbe {
        name: info.name,
        backend: format!("{:?}", info.backend),
        device_type: format!("{:?}", info.device_type),
        low_power,
    })
}
