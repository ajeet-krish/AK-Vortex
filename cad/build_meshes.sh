#!/usr/bin/env bash
set -euo pipefail

cd "$(dirname "$0")/.."

echo "Building OpenCASCADE STEP + curvature-refined STL meshes via Gmsh..."
for geo in cad/*.geo; do
  if [ "$geo" = "cad/grid_fin.geo" ]; then
    continue
  fi
  base="${geo%.geo}"
  gmsh "$geo" -0 -o "${base}.step" >/dev/null
  gmsh "$geo" -2 -format stl -bin -o "${base}.stl" >/dev/null
  echo "  -> ${base}.step + ${base}.stl"
done

echo "Generating high-density lofted airfoil STLs..."
python3 scripts/gen_hardware_stls.py

echo "All CAD assets built."
