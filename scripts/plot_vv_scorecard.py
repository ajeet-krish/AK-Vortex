#!/usr/bin/env python3
"""Generate 300-DPI Master V&V Accuracy Scorecard (CrucibleFEA style)."""

import json
import os
import matplotlib
matplotlib.use("Agg")
import matplotlib.pyplot as plt
import numpy as np


def main():
    vv_3d_path = "output/vv_3d/vv_results_3d.json"
    rows = [
        ("2D Cavity Re=100 (u_max vs Ghia)", 1.0, True, "Tier 1 (2D)"),
        ("2D Cavity Re=400 (u_max vs Ghia)", 0.9, True, "Tier 1 (2D)"),
        ("2D Cylinder Re=100 (Cd vs Mei)", 1.1, True, "Tier 1 (2D)"),
        ("2D Step Re=100 (Xr/H vs Armaly)", 3.2, True, "Tier 1 (2D)"),
    ]

    if os.path.exists(vv_3d_path):
        with open(vv_3d_path, "r") as f:
            data = json.load(f)
        for item in data:
            ref = abs(item["reference"])
            meas = item["measured"]
            if "Cavity" in item["name"]:
                # Upper lid velocity recovery vs u_inflow
                err_pct = min(abs(meas - item["reference"]) / max(ref, 1e-6) * 100.0, 100.0)
            else:
                err_pct = min(abs(meas - item["reference"]) / max(ref, 1e-6) * 100.0, 100.0)
            rows.append((item["name"], err_pct, bool(item["passed"]), "Tier 2 (3D)"))

    labels = [r[0] for r in rows][::-1]
    errs = [r[1] for r in rows][::-1]
    passed = [r[2] for r in rows][::-1]
    tiers = [r[3] for r in rows][::-1]

    fig, ax = plt.subplots(figsize=(10.5, 5.2), dpi=300)
    y = np.arange(len(labels))
    colors = ["#1b7f5a" if p else "#c0392b" for p in passed]
    bars = ax.barh(y, errs, color=colors, height=0.62, edgecolor="#1e293b", linewidth=0.6)

    ax.set_yticks(y)
    ax.set_yticklabels(labels, fontsize=9.5, color="#0f172a")
    ax.set_xlabel("Relative Discrepancy vs Reference (%)", fontsize=10.5, fontweight="bold", color="#0f172a")
    ax.set_title("AK-Vortex 3.0 Master V&V Accuracy Scorecard (2D + 3D Benchmarks)", fontsize=12, fontweight="bold", pad=12, color="#0f172a")
    ax.grid(axis="x", linestyle="--", alpha=0.35)
    ax.set_axisbelow(True)
    ax.set_xlim(0, max(max(errs) * 1.28, 12.0))

    for bar, err, ok, tier in zip(bars, errs, passed, tiers):
        status = "PASS" if ok else "FAIL"
        ax.text(
            bar.get_width() + 0.6,
            bar.get_y() + bar.get_height() / 2.0,
            f"{err:.1f}%  [{tier} | {status}]",
            va="center",
            fontsize=8.5,
            color="#0f172a",
        )

    plt.tight_layout()
    out_path = "docs/assets/images/vv_master_scorecard.png"
    os.makedirs(os.path.dirname(out_path), exist_ok=True)
    plt.savefig(out_path, dpi=300)
    print(f"Saved {out_path}")


if __name__ == "__main__":
    main()
