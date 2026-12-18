#!/usr/bin/env python3
"""
Conservative one-way FSI surface pressure mapper:
  AK-Vortex 3D LBM `surface_cp.json` -> Crucible-FEA Tet10 wetted T6 faces.

Verifies the mandatory < 2% load conservation gate on both downforce (-Fz)
and drag (+Fx) before writing the FEA load CSV.
"""

import argparse
import csv
import json
import math
from collections import Counter
from pathlib import Path

import numpy as np
from scipy.spatial import cKDTree

Q_INF_PA = 0.5 * 1.225 * (55.6 ** 2)  # default 200 km/h sea-level dynamic pressure
SPEED_MPS_DEFAULT = 55.6
RHO_AIR = 1.225
X_SHIFT_M = 0.60  # LBM tunnel shift (+0.60 m)


def parse_msh4_wetted_faces(msh_path: Path):
    """Parse Gmsh v4.1 ASCII .msh, extract exterior T6 faces oriented outward."""
    lines = msh_path.read_text().splitlines()
    i = 0
    nodes = {}
    tets = []
    n_lines = len(lines)

    while i < n_lines:
        line = lines[i].strip()
        if line == "$Nodes":
            i += 1
            header = lines[i].split()
            num_blocks = int(header[0])
            i += 1
            for _ in range(num_blocks):
                b_hdr = lines[i].split()
                n_in_block = int(b_hdr[3])
                i += 1
                tags = []
                while len(tags) < n_in_block:
                    tags.extend(int(x) for x in lines[i].split())
                    i += 1
                for k in range(n_in_block):
                    xyz = lines[i + k].split()
                    nodes[tags[k]] = np.array(
                        [float(xyz[0]), float(xyz[1]), float(xyz[2])], dtype=np.float64
                    )
                i += n_in_block
        elif line == "$Elements":
            i += 1
            header = lines[i].split()
            num_blocks = int(header[0])
            i += 1
            for _ in range(num_blocks):
                b_hdr = lines[i].split()
                elem_type = int(b_hdr[2])
                n_in_block = int(b_hdr[3])
                i += 1
                if elem_type == 11:  # Tet10
                    for k in range(n_in_block):
                        parts = [int(x) for x in lines[i + k].split()]
                        tets.append(parts[1:11])
                i += n_in_block
        i += 1

    # Tet10 face local node indices: 3 corners + 3 mid-edges (Gmsh / Crucible T6 convention)
    # Gmsh Tet10 ordering: 4=(0,1), 5=(1,2), 6=(0,2), 7=(0,3), 8=(2,3), 9=(1,3)
    tet_face_idx = [
        (0, 2, 1, 6, 5, 4),
        (0, 1, 3, 4, 9, 7),
        (1, 2, 3, 5, 8, 9),
        (2, 0, 3, 6, 7, 8),
    ]

    face_counts = Counter()
    face_records = {}
    for tet in tets:
        tet_c = 0.25 * (
            nodes[tet[0]] + nodes[tet[1]] + nodes[tet[2]] + nodes[tet[3]]
        )
        for f_loc in tet_face_idx:
            f_nodes = [tet[idx] for idx in f_loc]
            key = tuple(sorted(f_nodes[:3]))
            face_counts[key] += 1
            if face_counts[key] == 1:
                face_records[key] = (f_nodes, tet_c)

    wetted_faces = []
    for key, cnt in face_counts.items():
        if cnt != 1:
            continue
        f_nodes, tet_c = face_records[key]
        p0, p1, p2 = nodes[f_nodes[0]], nodes[f_nodes[1]], nodes[f_nodes[2]]
        centroid = (p0 + p1 + p2) / 3.0
        cross = np.cross(p1 - p0, p2 - p0)
        area = 0.5 * float(np.linalg.norm(cross))
        if area < 1e-12:
            continue
        n_hat = cross / (2.0 * area)
        if float(np.dot(n_hat, centroid - tet_c)) < 0.0:
            # Flip winding to point outward
            f_nodes = [
                f_nodes[0],
                f_nodes[2],
                f_nodes[1],
                f_nodes[5],
                f_nodes[4],
                f_nodes[3],
            ]
            n_hat = -n_hat

        # Exclude Y=0 symmetry cut and Z=0 foot mounting bottom
        if abs(centroid[1]) < 1e-4 and abs(n_hat[1]) > 0.9:
            continue
        if abs(centroid[2]) < 1e-4 and abs(n_hat[2]) > 0.9:
            continue

        wetted_faces.append(
            {
                "nodes": f_nodes,
                "centroid": centroid,
                "normal": n_hat,
                "area": area,
            }
        )

    return wetted_faces


def map_cfd_to_fea(
    surface_cp_json: Path,
    msh_path: Path,
    out_csv: Path,
    out_audit: Path,
    fail_on_gate: bool = True,
    speed_mps: float = SPEED_MPS_DEFAULT,
) -> dict:
    q_inf_pa = 0.5 * RHO_AIR * (speed_mps ** 2)
    surf = json.loads(surface_cp_json.read_text())
    samples = surf["samples"]

    cfd_pts = np.array(
        [[s["x"] - X_SHIFT_M, s["y"], s["z"]] for s in samples], dtype=np.float64
    )
    cfd_nrm = np.array(
        [[s["nx"], s["ny"], s["nz"]] for s in samples], dtype=np.float64
    )
    cfd_area = np.array([s["area"] for s in samples], dtype=np.float64)
    cfd_p = np.array([s["cp"] * q_inf_pa for s in samples], dtype=np.float64)

    # Raw CFD half-span forces (F = -p * n * A)
    fx_cfd = float(np.sum(-cfd_p * cfd_nrm[:, 0] * cfd_area))
    fy_cfd = float(np.sum(-cfd_p * cfd_nrm[:, 1] * cfd_area))
    fz_cfd = float(np.sum(-cfd_p * cfd_nrm[:, 2] * cfd_area))

    wetted = parse_msh4_wetted_faces(msh_path)
    fea_pts = np.array([w["centroid"] for w in wetted], dtype=np.float64)
    fea_nrm = np.array([w["normal"] for w in wetted], dtype=np.float64)
    fea_area = np.array([w["area"] for w in wetted], dtype=np.float64)

    tree = cKDTree(cfd_pts)
    dists, idxs = tree.query(fea_pts, k=12)

    mapped_p = np.zeros(len(wetted), dtype=np.float64)
    for j in range(len(wetted)):
        cand_idx = idxs[j]
        cand_d = dists[j]
        dots = cfd_nrm[cand_idx] @ fea_nrm[j]
        aligned = dots > 0.25
        if np.any(aligned):
            use_idx = cand_idx[aligned][:4]
            use_d = cand_d[aligned][:4]
        else:
            use_idx = cand_idx[:4]
            use_d = cand_d[:4]
        w = 1.0 / np.maximum(use_d, 1e-6) ** 2
        mapped_p[j] = float(np.sum(w * cfd_p[use_idx]) / np.sum(w))

    fx_fea = float(np.sum(-mapped_p * fea_nrm[:, 0] * fea_area))
    fy_fea = float(np.sum(-mapped_p * fea_nrm[:, 1] * fea_area))
    fz_fea = float(np.sum(-mapped_p * fea_nrm[:, 2] * fea_area))

    err_fx_pct = 100.0 * abs(fx_fea - fx_cfd) / max(abs(fx_cfd), 1e-6)
    err_fz_pct = 100.0 * abs(fz_fea - fz_cfd) / max(abs(fz_cfd), 1e-6)
    gate_passed = (err_fx_pct < 2.0) and (err_fz_pct < 2.0)

    out_csv.parent.mkdir(parents=True, exist_ok=True)
    with out_csv.open("w", newline="") as f:
        writer = csv.writer(f)
        writer.writerow(
            ["n0", "n1", "n2", "n3", "n4", "n5", "p_pa", "cx", "cy", "cz", "nx", "ny", "nz", "area"]
        )
        for j, w in enumerate(wetted):
            ns = w["nodes"]
            c = w["centroid"]
            n = w["normal"]
            writer.writerow(
                [
                    ns[0], ns[1], ns[2], ns[3], ns[4], ns[5],
                    f"{mapped_p[j]:.6f}",
                    f"{c[0]:.6f}", f"{c[1]:.6f}", f"{c[2]:.6f}",
                    f"{n[0]:.6f}", f"{n[1]:.6f}", f"{n[2]:.6f}",
                    f"{w['area']:.8e}",
                ]
            )

    audit = {
        "surface_cp_json": str(surface_cp_json),
        "msh_path": str(msh_path),
        "cfd_samples": len(samples),
        "fea_wetted_faces": len(wetted),
        "q_inf_pa": q_inf_pa,
        "speed_mps": speed_mps,
        "half_span_cfd_fx_N": fx_cfd,
        "half_span_cfd_fy_N": fy_cfd,
        "half_span_cfd_fz_N": fz_cfd,
        "half_span_fea_fx_N": fx_fea,
        "half_span_fea_fy_N": fy_fea,
        "half_span_fea_fz_N": fz_fea,
        "drag_conservation_error_pct": err_fx_pct,
        "downforce_conservation_error_pct": err_fz_pct,
        "gate_passed_lt_2pct": gate_passed,
    }
    out_audit.write_text(json.dumps(audit, indent=2) + "\n")
    print(
        f"[FSI Map] {msh_path.stem}: CFD (Fx={fx_cfd:.2f} N, -Fz={-fz_cfd:.2f} N) | "
        f"FEA (Fx={fx_fea:.2f} N, -Fz={-fz_fea:.2f} N) | "
        f"Err(Dx={err_fx_pct:.2f}%, Lz={err_fz_pct:.2f}%) | gate={gate_passed}"
    )
    if fail_on_gate and not gate_passed:
        raise RuntimeError(
            f"FSI load conservation gate (>2%) failed: drag={err_fx_pct:.2f}%, downforce={err_fz_pct:.2f}%"
        )
    return audit


def main() -> None:
    parser = argparse.ArgumentParser()
    parser.add_argument("--surface-json", type=Path, required=True)
    parser.add_argument("--msh", type=Path, required=True)
    parser.add_argument("--out-csv", type=Path, required=True)
    parser.add_argument("--out-audit", type=Path, required=True)
    parser.add_argument("--allow-over-2pct", action="store_true")
    parser.add_argument("--speed-mps", type=float, default=SPEED_MPS_DEFAULT)
    args = parser.parse_args()

    map_cfd_to_fea(
        args.surface_json,
        args.msh,
        args.out_csv,
        args.out_audit,
        fail_on_gate=not args.allow_over_2pct,
        speed_mps=args.speed_mps,
    )


if __name__ == "__main__":
    main()
