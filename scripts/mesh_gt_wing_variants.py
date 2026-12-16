#!/usr/bin/env python3
"""
Generate half-span (Y >= 0) CFD STLs for AK-Vortex and conformal 2-material
Tet10 .msh files for Crucible-FEA across all 4 GT swan-neck rear wing variants.
"""

import argparse
import json
import os
import subprocess
import tempfile
from pathlib import Path

CAD_ROOT = Path("/Users/ajeet/Projects/CAD/motorsport-rear-wing/variants")
AK_VORTEX_CAD = Path("/Users/ajeet/Projects/aerodynamics/AK-Vortex/cad")
AK_VORTEX_OUT = Path("/Users/ajeet/Projects/aerodynamics/AK-Vortex/output")
CRUCIBLE_CAD = Path("/Users/ajeet/Projects/Crucible-FEA/cad")
GMSH_BIN = "/opt/homebrew/bin/gmsh"

VARIANTS = {
    "v1_swept_baseline": {
        "center_chord_m": 0.260,
        "tip_chord_m": 0.230,
        "tip_sweep_x_m": 0.035,
        "aoa_deg": 8.0,
        "pylon_spacing_m": 0.680,
        "gurney_mm": 0.0,
    },
    "v2_straight_track": {
        "center_chord_m": 0.260,
        "tip_chord_m": 0.260,
        "tip_sweep_x_m": 0.000,
        "aoa_deg": 8.0,
        "pylon_spacing_m": 0.680,
        "gurney_mm": 0.0,
    },
    "v3_wide_stance": {
        "center_chord_m": 0.260,
        "tip_chord_m": 0.230,
        "tip_sweep_x_m": 0.035,
        "aoa_deg": 8.0,
        "pylon_spacing_m": 0.980,
        "gurney_mm": 0.0,
    },
    "v4_high_load_gurney": {
        "center_chord_m": 0.260,
        "tip_chord_m": 0.230,
        "tip_sweep_x_m": 0.035,
        "aoa_deg": 12.0,
        "pylon_spacing_m": 0.680,
        "gurney_mm": 12.0,
    },
}


def compute_planform_area(c_center: float, c_tip: float, span: float = 1.400) -> float:
    """
    Exact projected chord integral for quadratic spanwise taper:
    c(y) = c_center + (c_tip - c_center) * (y / (span/2))^2
    Integral over [-span/2, span/2] = span * (c_center + (c_tip - c_center) / 3).
    """
    return span * (c_center + (c_tip - c_center) / 3.0)


def write_cfd_stl(variant: str, step_path: Path, out_stl: Path) -> None:
    geo_content = f"""SetFactory("OpenCASCADE");
v() = ShapeFromFile("{step_path}");
Dilate {{{{0, 0, 0}}, 0.001}} {{ Volume{{v()}}; }}

// Slice half-span Y >= 0
Box(9999) = {{-0.5, 0.0, -0.5, 2.0, 1.5, 1.5}};
half() = BooleanIntersection {{ Volume{{v()}}; Delete; }} {{ Volume{{9999}}; Delete; }};

// Shift wing centerline LE from X=0 to X=0.60 m inside LBM tunnel
Translate {{0.60, 0.0, 0.0}} {{ Volume{{half()}}; }}

Mesh.MeshSizeFromCurvature = 20;
Mesh.MeshSizeMin = 0.0015;
Mesh.MeshSizeMax = 0.008;
Mesh.Algorithm = 6;
"""
    with tempfile.NamedTemporaryFile("w", suffix=".geo", delete=False) as tf:
        tf.write(geo_content)
        geo_path = tf.name

    try:
        subprocess.run(
            [GMSH_BIN, geo_path, "-2", "-format", "stl", "-bin", "-o", str(out_stl)],
            check=True,
            stdout=subprocess.PIPE,
            stderr=subprocess.STDOUT,
            text=True,
        )
    except subprocess.CalledProcessError as e:
        print("GMSH CFD ERROR:\n", e.stdout)
        raise
    finally:
        os.unlink(geo_path)


def write_fea_msh(
    variant: str,
    step_path: Path,
    out_msh: Path,
    coarse: bool = False,
) -> dict:
    lc_min = 0.0065 if coarse else 0.0035
    lc_max = 0.0260 if coarse else 0.0150

    geo_content = f"""SetFactory("OpenCASCADE");
v() = ShapeFromFile("{step_path}");
Dilate {{{{0, 0, 0}}, 0.001}} {{ Volume{{v()}}; }}

// Slice half-span Y >= 0
Box(9999) = {{-0.5, 0.0, -0.5, 2.0, 1.5, 1.5}};
half() = BooleanIntersection {{ Volume{{v()}}; Delete; }} {{ Volume{{9999}}; Delete; }};

Physical Volume("wing_assy") = {{half()}};
Physical Surface("boundary_faces") = Surface{{:}};

Mesh.MeshSizeFromCurvature = 0;
Mesh.MeshSizeMin = {lc_min};
Mesh.MeshSizeMax = {lc_max};
Mesh.Algorithm3D = 1;
Mesh.ElementOrder = 2;
Mesh.SecondOrderLinear = 1;
Mesh.MshFileVersion = 4.1;
"""
    with tempfile.NamedTemporaryFile("w", suffix=".geo", delete=False) as tf:
        tf.write(geo_content)
        geo_path = tf.name

    try:
        res = subprocess.run(
            [GMSH_BIN, geo_path, "-3", "-order", "2", "-format", "msh4", "-o", str(out_msh)],
            check=True,
            stdout=subprocess.PIPE,
            stderr=subprocess.STDOUT,
            text=True,
        )
        # Parse node/element counts from gmsh stdout
        nodes, tets = 0, 0
        for line in res.stdout.splitlines():
            if "nodes" in line and "elements" in line and "Info" in line:
                parts = line.split()
                for idx, tok in enumerate(parts):
                    if tok == "nodes" and idx > 0:
                        nodes = int(parts[idx - 1])
                    if tok == "elements" and idx > 0:
                        tets = int(parts[idx - 1])
        return {"nodes": nodes, "elements": tets, "msh_path": str(out_msh)}
    except subprocess.CalledProcessError as e:
        print("GMSH FEA ERROR:\n", e.stdout)
        raise
    finally:
        os.unlink(geo_path)


def main() -> None:
    parser = argparse.ArgumentParser()
    parser.add_argument("--variants", nargs="*", default=list(VARIANTS.keys()))
    parser.add_argument("--skip-fea", action="store_true")
    parser.add_argument("--skip-cfd", action="store_true")
    args = parser.parse_args()

    AK_VORTEX_CAD.mkdir(parents=True, exist_ok=True)
    AK_VORTEX_OUT.mkdir(parents=True, exist_ok=True)
    CRUCIBLE_CAD.mkdir(parents=True, exist_ok=True)

    metrics = {}
    for v in args.variants:
        cfg = VARIANTS[v]
        vdir = CAD_ROOT / v
        cfd_step = vdir / f"{v}_cfd_wall_clean.step"
        if not cfd_step.exists():
            cfd_step = vdir / f"{v}_cfd_wall.step"
        fea_step = vdir / f"{v}_assembly.step"

        s_ref_full = compute_planform_area(cfg["center_chord_m"], cfg["tip_chord_m"])
        entry = {
            **cfg,
            "s_ref_full_m2": round(s_ref_full, 6),
            "s_ref_half_m2": round(s_ref_full * 0.5, 6),
            "cfd_step": str(cfd_step),
            "fea_step": str(fea_step),
        }

        if not args.skip_cfd:
            out_stl = AK_VORTEX_CAD / f"gt_wing_{v}_half.stl"
            print(f"[CFD STL] {v} -> {out_stl}")
            write_cfd_stl(v, cfd_step, out_stl)
            entry["cfd_stl"] = str(out_stl)
            entry["cfd_stl_bytes"] = out_stl.stat().st_size

        if not args.skip_fea:
            out_msh = CRUCIBLE_CAD / f"gt_wing_{v}_half.msh"
            print(f"[FEA MSH] {v} (fine) -> {out_msh}")
            entry["fea_fine"] = write_fea_msh(v, cfd_step, out_msh, coarse=False)
            if v == "v1_swept_baseline":
                out_msh_c = CRUCIBLE_CAD / f"gt_wing_{v}_half_coarse.msh"
                print(f"[FEA MSH] {v} (coarse) -> {out_msh_c}")
                entry["fea_coarse"] = write_fea_msh(v, cfd_step, out_msh_c, coarse=True)

        metrics[v] = entry

    metrics_path = AK_VORTEX_OUT / "gt_wing_geometry_metrics.json"
    metrics_path.write_text(json.dumps(metrics, indent=2) + "\n")
    print(f"Wrote geometry metrics to {metrics_path}")


if __name__ == "__main__":
    main()
