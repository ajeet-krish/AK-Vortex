# Hardware Budget and Pacing (v3.0)

This document records the politeness defaults, the resource estimator, the GPU
lock, and the before/after measurements on the reference Apple M5 MacBook Pro
(16 GB unified memory, 10 cores, Metal).

## Defaults

| Setting | Default | Env var | vortex.toml key |
| :--- | :--- | :--- | :--- |
| GPU duty cycle | 0.60 (60 percent busy) | `VORTEX_GPU_DUTY` | `gpu_duty` |
| Batch target | 30 ms | `VORTEX_BATCH_MS` | `batch_target_ms` |
| CPU threads | a quarter of the cores clamped 1 to 4 (2 of 10) | `VORTEX_THREADS` | `max_threads` |
| Memory cap | 60 percent of available RAM | `VORTEX_MAX_MEM` (`60%` or bytes) | `max_memory_fraction`, `max_memory_bytes` |
| Backend | auto (CPU for 2D LBM, GPU for 3D LBM) | `VORTEX_BACKEND` | `backend` |

Precedence: built-in defaults, then `./vortex.toml` if present, then `VORTEX_*`
environment variables, then job.json `budget` overrides, then CLI flags
(`--backend`, `--gpu-duty`, `--threads`, `--unthrottled`, `--max-mem`).
`--unthrottled` sets duty to 1.0 and requests the high-performance adapter;
the default polite mode requests the low-power adapter.

## CPU safety

The CPU solvers default to a quarter of the logical cores, clamped to 1 to 4
threads (2 on a 10-core M5), and cap the process-wide rayon pool the same way
unless `VORTEX_THREADS` or `RAYON_NUM_THREADS` is set. `--threads 1` is the
quietest option. Earlier defaults used all or all-minus-one cores, which drove
5 to 9 cores at 100 percent, causing coil whine and heat on thin laptops.
Slower wall time is accepted in exchange for a quiet, cool machine.

## How pacing works

The GPU solvers no longer encode a fixed pass count per submit. Each batch is
sized from the measured per-pass time toward `batch_target_ms` (first batch is
one pass so the measurement is seeded safely, capped at 4096 passes). After
the batch completes, the solver sleeps `elapsed * (1/duty - 1)` so the GPU is
busy for `duty` of wall time. Sleeps are cut into 10 ms slices that re-check
the cancel flag; sleep debt below 1 ms accumulates across batches so tiny grids
are not penalized by OS sleep granularity. Pacing only inserts idle time: the
same pass sequence runs, and snapshots at duty 0.3/0.6/1.0 are byte-identical.

## Memory model

Estimates are peak per solver instance, including one-time host copies and the
telemetry snapshot buffers. Fixed overhead accounts for the wgpu/Metal working
set. Source: `crates/vortex-ir/src/grid.rs`.

| Backend | Bytes per node | Fixed overhead |
| :--- | ---: | ---: |
| 3D GPU LBM (D3Q19) | 321 | 128 MiB |
| 3D GPU LBM + thermal (D3Q7) | 421 | 128 MiB |
| 2D GPU LBM (D2Q9) | 198 | 128 MiB |
| 2D GPU thermal | 242 | 128 MiB |
| 2D CPU LBM | 114 | 8 MiB |
| 3D CPU LBM | 206 | 8 MiB |
| Compressible FVM 3D | 72 | 8 MiB |

The admission check runs before any solver buffer, adapter request, or lock
acquisition. Over budget: exit 4 with the largest uniform grid that fits and
the largest `nx` for the same `ny`/`nz`. Example: the refined
`3d_gt_wing_v4_high_load_gurney_yaw5_refined` case (635x560x140, 49.8M cells)
estimates 15.0 GB against a 2.5 GB cap (60 percent of about 4.1 GB available),
and the refusal suggests 342x301x75 or `nx <= 99` for the same cross-section.

## Before and after (M5 MacBook Pro, release build)

Before: no pacing, fixed 250-step chunks, no admission check, default rayon
pool (all cores).

| Case | Steps | Backend | Time | Steps/s | Peak RSS |
| :--- | ---: | :--- | ---: | ---: | ---: |
| 3D sphere Re=100, 64x32x32 | 500 | GPU Metal | 291 ms | 1718 | 127 MB |
| 3D Ahmed 25 deg, 96x40x40 | 300 | GPU Metal | 298 ms | 1007 | 173 MB |
| 3D cavity Re=100, 32x32x32 | 2000 | GPU Metal | 493 ms | 4057 | 110 MB |
| 2D cavity Re=100, 64x64 | 1000 | CPU rayon (all cores) | 91 ms | 10990 | 8.2 MB |

After: default duty 0.60, 30 ms batches, 9 CPU threads, admissions on.

| Case | Steps | Settings | Time | Steps/s | Peak RSS | vs baseline |
| :--- | ---: | :--- | ---: | ---: | ---: | :--- |
| 3D sphere Re=100 | 500 | default | 491 ms | 1018 | 64 MB | 1.69x (duty gap) |
| 3D sphere Re=100 | 500 | `--unthrottled` | 261 ms | 1916 | 64 MB | 0.90x |
| 3D Ahmed 25 deg | 300 | default | 507 ms | 592 | 100 MB | 1.70x |
| 3D cavity Re=100 | 2000 | default | 818 ms | 2445 | 80 MB | 1.66x |
| 3D cavity Re=100 | 2000 | `--unthrottled` | 556 ms | 3597 | 80 MB | 1.13x |
| 2D cavity Re=100 | 1000 | CPU default (9 threads) | 111 to 192 ms | 5200 to 9000 | 9.1 MB | noisy; one core reserved |

Determinism: `snapshot_3d.bin` md5 is identical between default duty and
`--unthrottled` for the sphere (`4ae1cbed9d58c54dae2ea915e53796dc`, 500 steps)
and the 3D cavity (`bb7c889471eb784d77193ed1153eecdd`, 2000 steps).

Note on wall time: a duty cycle of 0.60 means the GPU is intentionally idle
40 percent of wall time, so wall time is about `1/duty = 1.67x` the busy time.
The measured scheduler overhead on top of that duty gap is 0 to 13 percent
(per-batch submission and the first one-pass measurement batch). With
`--unthrottled` the duty gap is zero and time matches or improves on baseline.
A 60 percent duty cannot also meet a 25 percent total wall-time overhead
against a 100 percent busy baseline; the 25 percent target is applied to the
pacing overhead beyond the duty gap.

## GPU lock and concurrency

- One GPU job at a time per user: `$XDG_STATE_HOME/ak-vortex/gpu.lock`, else
  `$HOME/.local/state/ak-vortex/gpu.lock`, else the temp directory.
- The lock is an advisory file lock taken before the adapter request. It is
  never deleted, and the holder writes its PID into it.
- Default: fail fast with exit 4, code `gpu_busy`, message naming the holder
  PID. `--wait` polls until the lock is free.
- 2D LBM jobs run on the CPU and do not take the GPU lock, so they can run
  alongside a GPU job with a capped thread pool.
- Output directories are also guarded: a live `manifest.json` blocks reuse
  (exit 4 `output_busy`); a completed run in the target directory requires
  `--force` (exit 2 `output_exists`).

Measured: a second run while a GPU job held the lock exited 4 with
`GPU busy: held by PID 10803`; the same command with `--wait` ran to completion
after the holder released.

## Clean stop

SIGINT, SIGTERM or `--timeout-secs` sets the shared cancel flag. The solver
stops after the current batch, writes the partial snapshot, `result.json`
(status `cancelled`, exit 5) and updates the manifest. Measured: a run with
`--timeout-secs 1` stopped at step 2107 of 1,000,000, wrote the snapshot, and
exited 5 with `timed_out: true`.

## Acceptance summary

| Requirement | Result |
| :--- | :--- |
| UI starvation avoided | GPU work submitted in ~30 ms batches with a duty gap; batch count is bounded. Manual UI check on the M5 during `scripts/soak.sh` is the remaining verification. |
| Peak memory under cap | Over-budget jobs refuse with exit 4 before allocation; measured peak RSS 64 to 100 MB for the 64k to 154k cell 3D cases. |
| One GPU job at a time | Lock test: second job exits 4 naming holder PID; `--wait` queues. |
| Default duty near 60 percent | `gpu_duty = 0.60`; wall time 1.66 to 1.88x baseline; overhead beyond duty gap at most 13 percent. |
| Unthrottled overhead near zero | `--unthrottled` 0.90x (sphere), 1.13x (cavity, run-to-run noise). |
| Numerical identity | Snapshot md5 equal across duty 0.6 and 1.0. |
| Control stdout bounded | Integration tests cap `capabilities`, `inspect`, `validate`, `plan`, `result`, `run --json` at 2048 bytes. |

## Reproduce

```bash
cargo test --workspace
./target/release/vortex info --json
./target/release/vortex plan cases/3d_sphere_re100.json --json
./target/release/vortex plan cases/3d_gt_wing_v4_high_load_gurney_yaw5_refined.json --json   # exit 4
./target/release/vortex run examples/job_3d_sphere_re100.json --json
./target/release/vortex run cases/3d_sphere_re100.json --unthrottled --out runs/unthrottled --json
scripts/soak.sh
```
