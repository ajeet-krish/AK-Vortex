#!/usr/bin/env python3
"""
Generate 300-DPI publication figures and compact Three.js web JSON assets
from AK-Vortex 3D solver outputs.
"""

import json
import os
import matplotlib
matplotlib.use("Agg")
import matplotlib.pyplot as plt
import numpy as np

CASES = [
    ("3d_uav_wing_winglet", "3D Swept UAV Wing with Winglet", 2.5, 1.0, 1.2),
    ("3d_rear_wing_drs_closed", "3D Motorsport Rear Wing (DRS Closed)", 2.5, 1.0, 1.0),
    ("3d_rear_wing_drs_open", "3D Motorsport Rear Wing (DRS Open)", 2.5, 1.0, 1.0),
    ("3d_ducted_fan_shroud", "3D Ducted Fan Shroud & Stator Struts", 2.4, 1.0, 1.0),
    ("3d_finned_actuator", "3D Finned Robotics Actuator Housing", 2.4, 1.0, 1.0),
]

IMG_DIR = "docs/assets/images/cases3d"
WEB_DIR = "docs/assets/data/cases3d"


def process_case(case_id: str, title: str, lx: float, ly: float, lz: float):
    out_dir = os.path.join("output", case_id)
    with open(os.path.join(out_dir, "meta.json")) as f:
        meta = json.load(f)
    with open(os.path.join(out_dir, "snapshot_3d.json")) as f:
        snap = json.load(f)
    with open(os.path.join(out_dir, "surface_cp.json")) as f:
        surf = json.load(f)

    nx, ny, nz = snap["nx"], snap["ny"], snap["nz"]
    u_inf = 0.06
    p_inf = surf["p_inf"]
    q_inf = surf["q_inf"]

    u_arr = np.array(snap["u"], dtype=np.float32).reshape((nz, ny, nx))
    spd_arr = np.array(snap["speed"], dtype=np.float32).reshape((nz, ny, nx))
    p_arr = np.array(snap["pressure"], dtype=np.float32).reshape((nz, ny, nx))
    solid_arr = np.array(snap["solid"], dtype=np.uint8).reshape((nz, ny, nx))

    z_mid = nz // 2
    spd_slice = spd_arr[z_mid] / u_inf
    cp_slice = (p_arr[z_mid] - p_inf) / max(q_inf, 1e-8)
    solid_slice = solid_arr[z_mid] > 0

    spd_masked = np.ma.masked_where(solid_slice, spd_slice)
    cp_masked = np.ma.masked_where(solid_slice, cp_slice)

    fig, axes = plt.subplots(1, 3, figsize=(15.0, 4.3), dpi=300)
    cmap_vel = plt.get_cmap("jet").copy()
    cmap_vel.set_bad(color="#1e293b")
    cmap_cp = plt.get_cmap("RdBu_r").copy()
    cmap_cp.set_bad(color="#1e293b")

    extent = [0.0, lx, 0.0, ly]

    im0 = axes[0].imshow(
        spd_masked, origin="lower", extent=extent, cmap=cmap_vel,
        vmin=0.0, vmax=max(1.5, float(np.nanmax(spd_slice))), aspect="auto"
    )
    axes[0].set_title("Mid-Plane Velocity |V| / U_inf (jet)", fontsize=10.5, fontweight="bold")
    axes[0].set_xlabel("x (m)")
    axes[0].set_ylabel("y (m)")
    cb0 = fig.colorbar(im0, ax=axes[0], fraction=0.046, pad=0.04)
    cb0.set_label("|V| / U_inf", fontsize=8.5)

    cp_lim = float(np.percentile(np.abs(cp_slice[~solid_slice]), 98)) if np.any(~solid_slice) else 1.5
    cp_lim = max(cp_lim, 0.8)
    im1 = axes[1].imshow(
        cp_masked, origin="lower", extent=extent, cmap=cmap_cp,
        vmin=-cp_lim, vmax=cp_lim, aspect="auto"
    )
    axes[1].set_title("Mid-Plane Pressure Coefficient Cp (RdBu_r)", fontsize=10.5, fontweight="bold")
    axes[1].set_xlabel("x (m)")
    axes[1].set_ylabel("y (m)")
    cb1 = fig.colorbar(im1, ax=axes[1], fraction=0.046, pad=0.04)
    cb1.set_label("Cp", fontsize=8.5)

    y_coords = np.linspace(0.0, ly, ny)
    ix1 = int(0.60 * nx)
    ix2 = int(0.80 * nx)
    axes[2].plot(u_arr[z_mid, :, ix1] / u_inf, y_coords, label=f"x/L = 0.60", color="#1b4965", lw=1.8)
    axes[2].plot(u_arr[z_mid, :, ix2] / u_inf, y_coords, label=f"x/L = 0.80", color="#ca6702", lw=1.8, ls="--")
    axes[2].axvline(1.0, color="#64748b", lw=0.9, ls=":")
    axes[2].set_title("Wake Streamwise Profile u(y) / U_inf", fontsize=10.5, fontweight="bold")
    axes[2].set_xlabel("u / U_inf")
    axes[2].set_ylabel("y (m)")
    axes[2].grid(True, alpha=0.3)
    axes[2].legend(loc="upper left", fontsize=8.5)

    info = (
        f"Re = {meta['reynolds']:.0f}\n"
        f"Cd = {meta['cd']:.4f}\n"
        f"Cl = {meta['cl']:.4f}\n"
        f"Grid: {nx}x{ny}x{nz}\n"
        f"{meta['backend']}\n"
        f"Time: {meta['elapsed_ms']} ms"
    )
    axes[2].text(
        0.04, 0.05, info, transform=axes[2].transAxes, fontsize=8.0,
        verticalalignment="bottom", bbox=dict(boxstyle="round,pad=0.35", facecolor="#f8fafc", edgecolor="#cbd5e1", alpha=0.92)
    )

    fig.suptitle(f"{title} (1000 Steps)", fontsize=12.5, fontweight="bold", y=0.99)
    plt.tight_layout(rect=[0, 0, 1, 0.95])
    os.makedirs(IMG_DIR, exist_ok=True)
    png_path = os.path.join(IMG_DIR, f"{case_id}_analysis.png")
    plt.savefig(png_path, dpi=300)
    plt.close(fig)

    # Export compact Three.js 3D web asset
    samples = surf["samples"]
    stride = max(1, len(samples) // 12000)
    sub = samples[::stride]
    pts = [[round(s["x"], 4), round(s["y"], 4), round(s["z"], 4)] for s in sub]
    cps = [round(s["cp"], 4) for s in sub]
    cp_min = float(min(cps)) if cps else -1.0
    cp_max = float(max(cps)) if cps else 1.0

    web_payload = {
        "case_id": case_id,
        "name": title,
        "meta": {
            "grid": f"{nx}x{ny}x{nz}",
            "reynolds": meta["reynolds"],
            "cd": round(meta["cd"], 4),
            "cl": round(meta["cl"], 4),
            "max_speed": round(meta["max_speed"], 4),
            "elapsed_ms": meta["elapsed_ms"],
            "backend": meta["backend"],
            "surface_faces": len(samples),
        },
        "cp_range": [round(cp_min, 3), round(cp_max, 3)],
        "points": pts,
        "cp": cps,
    }
    os.makedirs(WEB_DIR, exist_ok=True)
    web_path = os.path.join(WEB_DIR, f"{case_id}_web.json")
    with open(web_path, "w") as f:
        json.dump(web_payload, f, separators=(",", ":"))

    print(
        f"{case_id}: solid_cells={int(solid_arr.sum())} surface_faces={len(samples)} "
        f"cd={meta['cd']:.4f} cl={meta['cl']:.4f} cp=[{cp_min:.3f}, {cp_max:.3f}] "
        f"web_pts={len(pts)} elapsed={meta['elapsed_ms']}ms"
    )
    return meta, u_arr, solid_arr


def plot_drs_comparison():
    with open("output/3d_rear_wing_drs_closed/meta.json") as f:
        m_closed = json.load(f)
    with open("output/3d_rear_wing_drs_open/meta.json") as f:
        m_open = json.load(f)

    fig, axes = plt.subplots(1, 2, figsize=(10.5, 4.2), dpi=300)
    labels = ["DRS Closed (28 deg)", "DRS Open (4 deg)"]
    cds = [m_closed["cd"], m_open["cd"]]
    downforces = [-m_closed["cl"], -m_open["cl"]]

    x = np.arange(len(labels))
    w = 0.34
    b1 = axes[0].bar(x - w / 2, downforces, width=w, label="Downforce (-Cl)", color="#1b4965", edgecolor="#0f172a")
    b2 = axes[0].bar(x + w / 2, cds, width=w, label="Drag (Cd)", color="#ca6702", edgecolor="#0f172a")
    axes[0].set_xticks(x)
    axes[0].set_xticklabels(labels, fontsize=9.5)
    axes[0].set_ylabel("Force Coefficient", fontsize=10, fontweight="bold")
    axes[0].set_title("Aerodynamic Force Comparison", fontsize=11, fontweight="bold")
    axes[0].grid(axis="y", alpha=0.3)
    axes[0].legend(fontsize=9)
    for bar in list(b1) + list(b2):
        axes[0].text(
            bar.get_x() + bar.get_width() / 2,
            bar.get_height() + 0.02,
            f"{bar.get_height():.3f}",
            ha="center", va="bottom", fontsize=8.5
        )

    eff = [d / max(c, 1e-6) for d, c in zip(downforces, cds)]
    b3 = axes[1].bar(labels, eff, width=0.45, color=["#1b7f5a", "#64748b"], edgecolor="#0f172a")
    axes[1].set_ylabel("Downforce-to-Drag Ratio (-Cl / Cd)", fontsize=10, fontweight="bold")
    axes[1].set_title("Aerodynamic Efficiency (-Cl / Cd)", fontsize=11, fontweight="bold")
    axes[1].grid(axis="y", alpha=0.3)
    for bar in b3:
        axes[1].text(
            bar.get_x() + bar.get_width() / 2,
            bar.get_height() + 0.015,
            f"{bar.get_height():.3f}",
            ha="center", va="bottom", fontsize=8.5
        )

    fig.suptitle("Motorsport Rear Wing: DRS Closed vs DRS Open (Re=1000, 120x48x48)", fontsize=12, fontweight="bold")
    plt.tight_layout(rect=[0, 0, 1, 0.94])
    out_path = os.path.join(IMG_DIR, "rear_wing_drs_comparison.png")
    plt.savefig(out_path, dpi=300)
    plt.close(fig)
    print(f"Saved {out_path}")


if __name__ == "__main__":
    for cid, title, lx, ly, lz in CASES:
        process_case(cid, title, lx, ly, lz)
    plot_drs_comparison()
