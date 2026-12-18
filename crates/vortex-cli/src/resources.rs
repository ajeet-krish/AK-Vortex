//! Host resource probes: RAM, CPU topology, own RSS and process liveness.
//! Portable: `sysinfo` for memory and core counts, `ps` for RSS and liveness
//! (returns `None`/`false` when `ps` is unavailable).

use serde::Serialize;
use sysinfo::System;

#[derive(Debug, Clone, Serialize)]
pub struct SystemResources {
    pub total_ram_bytes: u64,
    pub available_ram_bytes: u64,
    pub logical_cpus: usize,
    pub physical_cpus: Option<usize>,
}

/// macOS: sysinfo's available_memory only counts completely free pages, which
/// is near zero on an active machine. Reclaimable inactive, speculative and
/// purgeable pages count as available, so read `vm_stat` for that.
#[cfg(target_os = "macos")]
fn available_ram_bytes(fallback: u64) -> u64 {
    let Ok(output) = std::process::Command::new("vm_stat").output() else {
        return fallback;
    };
    let text = String::from_utf8_lossy(&output.stdout);
    let mut page_size: u64 = 4096;
    if let Some(idx) = text.find("page size of ") {
        let rest = &text[idx + "page size of ".len()..];
        if let Some(token) = rest.split_whitespace().next() {
            if let Ok(size) = token.parse::<u64>() {
                page_size = size;
            }
        }
    }
    let mut pages = 0u64;
    for line in text.lines() {
        let trimmed = line.trim_start();
        for key in [
            "Pages free:",
            "Pages inactive:",
            "Pages speculative:",
            "Pages purgeable:",
        ] {
            if trimmed.starts_with(key) {
                if let Some(value) = trimmed.split(':').nth(1) {
                    let digits = value.trim().trim_end_matches('.').replace(',', "");
                    if let Ok(count) = digits.parse::<u64>() {
                        pages = pages.saturating_add(count);
                    }
                }
            }
        }
    }
    if pages == 0 {
        fallback
    } else {
        pages.saturating_mul(page_size)
    }
}

#[cfg(not(target_os = "macos"))]
fn available_ram_bytes(fallback: u64) -> u64 {
    fallback
}

/// Read current total and available RAM plus CPU topology.
pub fn probe_system() -> SystemResources {
    let mut sys = System::new();
    sys.refresh_memory();
    let physical = sys.physical_core_count();
    let logical = std::thread::available_parallelism()
        .map(|n| n.get())
        .unwrap_or_else(|_| physical.unwrap_or(1));
    let fallback_available = sys.available_memory();
    SystemResources {
        total_ram_bytes: sys.total_memory(),
        available_ram_bytes: available_ram_bytes(fallback_available),
        logical_cpus: logical,
        physical_cpus: physical,
    }
}

/// Current resident set size of this process in bytes, if `ps` works.
pub fn current_rss_bytes() -> Option<u64> {
    let pid = std::process::id().to_string();
    let output = std::process::Command::new("ps")
        .args(["-o", "rss=", "-p", &pid])
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    let text = String::from_utf8_lossy(&output.stdout);
    let kb: u64 = text.trim().parse().ok()?;
    Some(kb.saturating_mul(1024))
}

/// Whether a process with `pid` currently exists.
pub fn process_alive(pid: u32) -> bool {
    if pid == 0 {
        return false;
    }
    let output = std::process::Command::new("ps")
        .args(["-o", "pid=", "-p", &pid.to_string()])
        .output();
    match output {
        Ok(o) if o.status.success() => !String::from_utf8_lossy(&o.stdout).trim().is_empty(),
        _ => false,
    }
}
