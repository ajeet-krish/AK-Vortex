#!/usr/bin/env python3
"""Post-process 3D compressible FVM results into 300-DPI shock plots and Three.js web JSON."""

import json
import os
import matplotlib
matplotlib.use("Agg")
import matplotlib.pyplot as plt
import numpy as np


def main():
    case_id = "3d_titanium_grid_fin_m25"
    title = "3D Supersonic Titanium Grid Fin (Ma = 2.5)"
    lx, ly, lz = 2.4, 1.0, 1.0
    out_dir = os.path.join("output", case_id)

    with open(os.path.join(out_dir, "meta.json")) as f:
        meta = json.load(f)
    with open(os.path.join(out_dir, "snapshot_3d.json")) as f:
        snap = json.load(f)
    with open(os.path.join(out_dir, "mach_3d.json")) as f:
        mach_raw = json.load(f)
    with open(os.path.join(out_dir, "surface_cp.json")) as f:
        surf = json.load(f)

    nx, ny, nz = snap["nx"], snap["ny"], snap["nz"]
    p_inf = 1.0 / 1.4

    mach_arr = np.array(mach_raw, dtype=np.float32).reshape((nz, ny, nx))
    p_arr = np.array(snap["pressure"], dtype=np.float32).reshape((nz, ny, nx))
    solid_arr = np.array(snap["solid"], dtype=np.uint8).reshape((nz, ny, nx))

    z_mid = nz // 2
    solid_slice = solid_arr[z_mid] > 0
    mach_slice = np.ma.masked_where(solid_slice, mach_arr[z_mid])
    pratio_slice = np.ma.masked_where(solid_slice, p_arr[z_mid] / p_inf)

    fig, axes = plt.subplots(1, 3, figsize=(15.0, 4.3), dpi=300)
    cmap_ma = plt.get_cmap("inferno").copy()
    cmap_ma.set_bad(color="#1e293b")
    cmap_pr = plt.get_cmap("RdBu_r").copy()
    cmap_pr.set_bad(color="#1e293b")

    extent = [0.0, lx, 0.0, ly]

    im0 = axes[0].imshow(
        mach_slice, origin="lower", extent=extent, cmap=cmap_ma,
        vmin=0.0, vmax=max(2.6, float(np.nanmax(mach_slice))), aspect="auto"
    )
    axes[0].set_title("Mid-Plane Mach Number (inferno)", fontsize=10.5, fontweight="bold")
    axes[0].set_xlabel("x (m)")
    axes[0].set_ylabel("y (m)")
    cb0 = fig.colorbar(im0, ax=axes[0], fraction=0.046, pad=0.04)
    cb0.set_label("Mach", fontsize=8.5)

    p_max_ratio = float(np.nanmax(p_arr / p_inf))
    im1 = axes[1].imshow(
        pratio_slice, origin="lower", extent=extent, cmap=cmap_pr,
        vmin=0.2, vmax=min(8.0, p_max_ratio), aspect="auto"
    )
    axes[1].set_title("Mid-Plane Static Pressure Ratio p / p_inf", fontsize=10.5, fontweight="bold")
    axes[1].set_xlabel("x (m)")
    axes[1].set_ylabel("y (m)")
    cb1 = fig.colorbar(im1, ax=axes[1], fraction=0.046, pad=0.04)
    cb1.set_label("p / p_inf", fontsize=8.5)

    x_coords = np.linspace(0.0, lx, nx)
    y_c = int(0.50 * ny)
    axes[2].plot(x_coords, mach_arr[z_mid, y_c, :], label="Mach (centerline)", color="#1b4965", lw=1.8)
    axes[2].plot(x_coords, p_arr[z_mid, y_c, :] / p_inf, label="p / p_inf (centerline)", color="#ca6702", lw=1.8, ls="--")
    axes[2].axvline(0.60, color="#64748b", lw=0.9, ls=":")
    axes[2].axvline(0.90, color="#64748b", lw=0.9, ls=":")
    axes[2].set_title("Axial Shock Profile Through Lattice Cell", fontsize=10.5, fontweight="bold")
    axes[2].set_xlabel("x (m)")
    axes[2].set_ylabel("Mach / Pressure Ratio")
    axes[2].grid(True, alpha=0.3)
    axes[2].legend(loc="upper right", fontsize=8.5)

    max_mach = float(np.max(mach_arr))
    info = (
        f"Ma_inf = 2.50\n"
        f"Cd = {meta['cd']:.4f}\n"
        f"p_max/p_inf = {p_max_ratio:.2f}\n"
        f"Grid: {nx}x{ny}x{nz}\n"
        f"Time: {meta['elapsed_ms']} ms"
    )
    axes[2].text(
        0.04, 0.05, info, transform=axes[2].transAxes, fontsize=8.0,
        verticalalignment="bottom", bbox=dict(boxstyle="round,pad=0.35", facecolor="#f8fafc", edgecolor="#cbd5e1", alpha=0.92)
    )

    fig.suptitle(f"{title} (HLLC + MUSCL + SSP-RK2, 250 Steps)", fontsize=12.5, fontweight="bold", y=0.99)
    plt.tight_layout(rect=[0, 0, 1, 0.95])
    os.makedirs("docs/assets/images/cases3d", exist_ok=True)
    png_path = f"docs/assets/images/cases3d/{case_id}_analysis.png"
    plt.savefig(png_path, dpi=300)
    plt.close(fig)

    # Export Three.js 3D surface Cp JSON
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
            "mach": 2.5,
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
    os.makedirs("docs/assets/data/cases3d", exist_ok=True)
    web_path = f"docs/assets/data/cases3d/{case_id}_web.json"
    with open(web_path, "w") as f:
        json.dump(web_payload, f, separators=(",", ":"))

    print(
        f"{case_id}: solid_cells={int(solid_arr.sum())} surface_faces={len(samples)} "
        f"cd={meta['cd']:.4f} cl={meta['cl']:.4f} p_max/p_inf={p_max_ratio:.3f} "
        f"max_mach={max_mach:.3f} cp=[{cp_min:.3f}, {cp_max:.3f}] elapsed={meta['elapsed_ms']}ms"
    )


if __name__ == "__main__":
    main()
