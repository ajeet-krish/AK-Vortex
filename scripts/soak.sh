#!/usr/bin/env bash
# Soak test: three concurrent GPU jobs under the default budget.
# Verifies: one GPU job at a time, fast refusal for the second job, --wait
# queueing, bounded RSS, control-plane responsiveness, clean timeout stop.
set -u
cd "$(dirname "$0")/.."

VORTEX="${VORTEX:-./target/release/vortex}"
if [ ! -x "$VORTEX" ]; then
  echo "missing $VORTEX; build with: cargo build --release -p vortex-cli" >&2
  exit 1
fi
ROOT="${1:-runs/soak}"
rm -rf "$ROOT"
mkdir -p "$ROOT"

pass=0
fail=0
check() {
  if [ "$1" = "$2" ]; then
    echo "PASS $3"
    pass=$((pass + 1))
  else
    echo "FAIL $3 (got '$1', expected '$2')"
    fail=$((fail + 1))
  fi
}

# Job A holds the GPU lock until its timeout.
"$VORTEX" run cases/3d_cavity_re100.json --steps 1000000 --timeout-secs 6 \
  --out "$ROOT/a" --json >"$ROOT/a.json" 2>"$ROOT/a.err" &
pid_a=$!
sleep 0.7

# Job B must refuse immediately with exit 4 (gpu_busy).
"$VORTEX" run cases/3d_sphere_re100.json --steps 100 --out "$ROOT/b" --json \
  >"$ROOT/b.json" 2>"$ROOT/b.err"
code_b=$?
check "$code_b" "4" "second GPU job refused while lock held (exit 4)"

# Control plane must answer quickly while A runs.
t0=$(python3 -c 'import time; print(time.time())')
"$VORTEX" info --json >"$ROOT/info.json" 2>/dev/null
t1=$(python3 -c 'import time; print(time.time())')
elapsed=$(python3 -c "print(round($t1 - $t0, 3))")
within=$(python3 -c "print(1 if $elapsed < 1.5 else 0)")
check "$within" "1" "vortex info responds under 1.5 s while GPU job runs (${elapsed}s)"

# Sample job A resident memory while it runs.
rss_kb=0
if kill -0 "$pid_a" 2>/dev/null; then
  rss_kb=$(ps -o rss= -p "$pid_a" 2>/dev/null | tr -d ' ')
fi
rss_kb=${rss_kb:-0}
if [ "$rss_kb" -gt 0 ] && [ "$rss_kb" -lt 4000000 ]; then
  check "under4gb" "under4gb" "job A RSS ${rss_kb} KB stays under 4 GB"
else
  check "rss_${rss_kb}" "under4gb" "job A RSS sample within budget"
fi

# Job C with --wait queues behind A and completes after release.
"$VORTEX" run cases/3d_sphere_re100.json --steps 100 --out "$ROOT/c" --wait --json \
  >"$ROOT/c.json" 2>"$ROOT/c.err"
code_c=$?
check "$code_c" "0" "third GPU job with --wait completes after holder releases"

wait "$pid_a" 2>/dev/null
code_a=$(python3 - "$ROOT/a.json" <<'PY'
import json, sys
try:
    print(json.load(open(sys.argv[1])).get("exit_code", 1))
except Exception:
    print(1)
PY
)
check "$code_a" "5" "holder stopped cleanly at timeout (exit 5)"
if grep -q '"status":"cancelled"' "$ROOT/a.json"; then
  check ok ok "holder wrote cancelled result"
else
  check missing ok "holder wrote cancelled result"
fi
if [ -f "$ROOT/a/snapshot_3d.bin" ]; then
  check ok ok "cancelled run wrote snapshot_3d.bin"
else
  check missing ok "cancelled run wrote snapshot_3d.bin"
fi
if grep -q 'gpu_busy' "$ROOT/b.json"; then
  check ok ok "second job error code is gpu_busy"
else
  check missing ok "second job error code is gpu_busy"
fi

echo "soak: $pass passed, $fail failed ($ROOT)"
[ "$fail" -eq 0 ]
