# Deprecation Notice

Last updated: 2026-12-08

The legacy Tauri desktop app in this directory is being phased out in favor of the pure-Rust
GPUI app at `crates/vortex-app`.

## Status

Feature-frozen. New features go to `vortex-app` only.

- What still gets merged: crash fixes, security fixes, build fixes for supported platforms.
- What no longer gets merged: new cases, new UI panels, new solver features, new exports.
- Migration path: `cargo run -p vortex-app` from the repository root.

## Data note

No settings or saved cases were found in this app, so no automatic migration is planned.
Existing `output/` artifacts remain readable by `vortex-app` in read-only mode.

## Timeline

Deletion after a 2 to 4 week dual-run beta with no must-have regressions.

## Deferred capabilities

These will not block deletion: C-grid / O-grid topology, sweep / GCI, compressible runs,
report-plot polish, live BYOK LLM calls.
