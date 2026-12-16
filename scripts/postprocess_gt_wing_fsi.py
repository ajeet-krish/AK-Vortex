#!/usr/bin/env python3
"""
Post-process AK-Vortex 3D LBM-LES + Crucible-FEA one-way FSI results across all
four GT swan-neck rear wing variants (V1-V4) into 300-DPI LinkedIn/portfolio
charts, slice plots, matched-camera split-view hero renders, and a 3D turntable GIF.
"""

import json
import struct
import xml.etree.ElementTree as ET
from pathlib import Path

import matplotlib
matplotlib.use("Agg")
import matplotlib.pyplot as plt
from matplotlib.colors import Normalize
from matplotlib.cm import ScalarMappable
from mpl_toolkits.mplot3d import Axes3D  # noqa: F401
import numpy as np
from PIL import Image

AK_ROOT = Path("/Users/ajeet/Projects/aerodynamics/AK-Vortex")
CR_ROOT = Path("/Users/ajeet/Projects/Crucible-FEA")
OUT_IMG = AK_ROOT / "docs/assets/gt_wing_fsi"

VARIANTS = [
    ("v1_swept_baseline", "V1: Swept Baseline", 0.340),
    ("v2_straight_track", "V2: Straight Track", 0.340),
    ("v3_wide_stance", "V3: Wide Stance", 0.490),
    ("v4_high_load_gurney", "V4: High-Load Gurney", 0.340),
]

LX, LY, LZ = 2.2, 1.1, 0.9
X_SHIFT = 0.60
U_INFLOW_LAT = 0.06
Q_INF_PA = 0.5 * 1.225 * (55.6 ** 2)


def read_snapshot_3d_bin(path: Path):
    data = path.read_bytes()
    magic = data[:4]
    if magic != b"V3D1":
        raise ValueError(f"Unexpected magic {magic} in {path}")
    nx, ny, nz, step = struct.unpack_from("<IIIQ", data, 4)
    n = nx * ny * nz
    offset = 20
    arrays = []
    for _ in range(6):
        arr = np.frombuffer(data, dtype="<f4", count=n, offset=offset).reshape((nz, ny, nx))
        arrays.append(arr)
        offset += n * 4
    solid = np.frombuffer(data, dtype=np.uint8, count=n, offset=offset).reshape((nz, ny, nx))
    u, v, w, speed, rho, pressure = arrays
    return {
        "nx": nx, "ny": ny, "nz": nz, "step": step,
        "u": u, "v": v, "w": w, "speed": speed, "rho": rho, "pressure": pressure,
        "solid": solid,
    }


def read_vtu_data(vtu_path: Path):
    """Parse ASCII XML .vtu from Crucible-FEA."""
    tree = ET.parse(vtu_path)
    root = tree.getroot()
    piece = root.find(".//Piece")
    n_pts = int(piece.attrib["NumberOfPoints"])
    n_cells = int(piece.attrib["NumberOfCells"])

    pts_txt = piece.find("./Points/DataArray").text.strip().split()
    pts = np.array([float(x) for x in pts_txt], dtype=np.float64).reshape((n_pts, 3))

    disp_da = piece.find("./PointData/DataArray[@Name='Displacement']")
    disp = np.array([float(x) for x in disp_da.text.strip().split()], dtype=np.float64).reshape((n_pts, 3))

    conn_da = piece.find("./Cells/DataArray[@Name='connectivity']")
    conn_raw = [int(x) for x in conn_da.text.strip().split()]
    # Tet10 has 10 nodes per cell
    conn = np.array(conn_raw, dtype=np.int64).reshape((n_cells, 10))

    vm_da = piece.find("./CellData/DataArray[@Name='VonMises']")
    vm_mpa = np.array([float(x) for x in vm_da.text.strip().split()], dtype=np.float64) / 1e6

    return pts, disp, conn, vm_mpa


def collect_metrics():
    geom = json.loads((AK_ROOT / "output/gt_wing_geometry_metrics.json").read_text())
    rows = []
    for vkey, label, pylon_y in VARIANTS:
        audit = json.loads((CR_ROOT / f"output/gt_wing_{vkey}_fsi_audit.json").read_text())
        fea = json.loads((CR_ROOT / f"output/gt_wing_{vkey}/result_summary.json").read_text())
        s_ref_full = geom[vkey]["s_ref_full_m2"]
        df_full = -2.0 * audit["half_span_cfd_fz_N"]
        drag_full = 2.0 * audit["half_span_cfd_fx_N"]
        cl_plan = df_full / (Q_INF_PA * s_ref_full)
        cd_plan = drag_full / (Q_INF_PA * s_ref_full)
        rows.append({
            "key": vkey,
            "label": label,
            "short": vkey.split("_")[0].upper(),
            "pylon_y": pylon_y,
            "s_ref_full_m2": s_ref_full,
            "mass_kg": fea["full_mass_kg"],
            "downforce_N": df_full,
            "drag_N": drag_full,
            "cl": cl_plan,
            "cd": cd_plan,
            "cl_s": cl_plan * s_ref_full,
            "cd_s": cd_plan * s_ref_full,
            "ld": df_full / max(drag_full, 1e-6),
            "err_lz_pct": audit["downforce_conservation_error_pct"],
            "err_dx_pct": audit["drag_conservation_error_pct"],
            "tip_mm": fea["tip_deflection_mm"],
            "mid_mm": fea["midspan_deflection_mm"],
            "twist_deg": fea["tip_twist_deg"],
            "al_nom_mpa": fea["al_nominal_von_mises_mpa"],
            "al_max_mpa": fea["al_max_von_mises_mpa"],
            "cfrp_max_mpa": fea["cfrp_max_von_mises_mpa"],
            "sf_al_nom": fea["safety_factor_al_nominal"],
            "df_per_kg": df_full / fea["full_mass_kg"],
            "fsi_valid": fea["one_way_fsi_valid"],
        })

    # Coarse v1 for sensitivity
    audit_c = json.loads((CR_ROOT / "output/gt_wing_v1_coarse_fsi_audit.json").read_text())
    fea_c = json.loads((CR_ROOT / "output/gt_wing_v1_coarse/result_summary.json").read_text())
    coarse_v1 = {
        "downforce_N": -2.0 * audit_c["half_span_cfd_fz_N"],
        "drag_N": 2.0 * audit_c["half_span_cfd_fx_N"],
        "tip_mm": fea_c["tip_deflection_mm"],
        "al_nom_mpa": fea_c["al_nominal_von_mises_mpa"],
    }
    return rows, coarse_v1


def plot_master_comparison(rows, coarse_v1):
    plt.rcParams.update({"font.size": 9, "axes.edgecolor": "#cbd5e1", "axes.linewidth": 0.8})
    fig, axes = plt.subplots(2, 3, figsize=(15.5, 9.2), dpi=300)
    fig.patch.set_facecolor("#ffffff")
    labels = [r["short"] for r in rows]
    x = np.arange(len(rows))
    colors = ["#1b4965", "#2a9d8f", "#457b9d", "#d95f02"]

    # 1. Downforce & Drag
    ax = axes[0, 0]
    w = 0.36
    b1 = ax.bar(x - w / 2, [r["downforce_N"] for r in rows], w, label="Downforce (-Fz)", color="#1b4965")
    b2 = ax.bar(x + w / 2, [r["drag_N"] for r in rows], w, label="Drag (+Fx)", color="#e76f51")
    ax.set_xticks(x); ax.set_xticklabels(labels, fontweight="bold")
    ax.set_ylabel("Full-Wing Force (N)")
    ax.set_title("Aerodynamic Loads @ 200 km/h", fontweight="bold")
    ax.grid(axis="y", alpha=0.3)
    ax.legend(fontsize=8, loc="upper left")
    ax.set_ylim(0, max(r["downforce_N"] for r in rows) * 1.18)
    for b in b1:
        ax.text(b.get_x() + b.get_width() / 2, b.get_height() + 4, f"{b.get_height():.0f}", ha="center", va="bottom", fontsize=7.5)
    for b in b2:
        ax.text(b.get_x() + b.get_width() / 2, b.get_height() + 4, f"{b.get_height():.0f}", ha="center", va="bottom", fontsize=7.5)

    # 2. L/D Efficiency
    ax = axes[0, 1]
    bars = ax.bar(x, [r["ld"] for r in rows], 0.55, color=colors)
    ax.set_xticks(x); ax.set_xticklabels(labels, fontweight="bold")
    ax.set_ylabel("L/D Ratio")
    ax.set_title("Aerodynamic Efficiency (L/D)", fontweight="bold")
    ax.grid(axis="y", alpha=0.3)
    ax.set_ylim(0, max(r["ld"] for r in rows) * 1.22)
    for b, r in zip(bars, rows):
        ax.text(b.get_x() + b.get_width() / 2, b.get_height() + 0.05, f"{r['ld']:.2f}\n(CL={r['cl']:.2f})", ha="center", va="bottom", fontsize=7.5)

    # 3. Tip vs Midspan Deflection
    ax = axes[0, 2]
    b1 = ax.bar(x - w / 2, [r["tip_mm"] for r in rows], w, label="Wingtip", color="#264653")
    b2 = ax.bar(x + w / 2, [r["mid_mm"] for r in rows], w, label="Midspan (Y=0)", color="#2a9d8f")
    ax.set_xticks(x); ax.set_xticklabels(labels, fontweight="bold")
    ax.set_ylabel("Vertical Deflection (mm)")
    ax.set_title("Structural Bending Deflection (< 14 mm FSI Gate)", fontweight="bold")
    ax.grid(axis="y", alpha=0.3)
    ax.legend(fontsize=8, loc="upper left")
    ax.set_ylim(0, max(r["tip_mm"] for r in rows) * 1.25)
    for b in list(b1) + list(b2):
        ax.text(b.get_x() + b.get_width() / 2, b.get_height() + 0.015, f"{b.get_height():.2f}", ha="center", va="bottom", fontsize=7.5)

    # 4. Aluminum Pylon Stress & SF
    ax = axes[1, 0]
    bars = ax.bar(x, [r["al_nom_mpa"] for r in rows], 0.55, color=colors)
    ax.set_xticks(x); ax.set_xticklabels(labels, fontweight="bold")
    ax.set_ylabel("Nominal von Mises Stress (MPa)")
    ax.set_title("6061-T6 Pylon Arch Stress & Safety Factor", fontweight="bold")
    ax.grid(axis="y", alpha=0.3)
    ax.set_ylim(0, max(r["al_nom_mpa"] for r in rows) * 1.28)
    for b, r in zip(bars, rows):
        ax.text(b.get_x() + b.get_width() / 2, b.get_height() + 0.15, f"{r['al_nom_mpa']:.1f} MPa\nSF={r['sf_al_nom']:.1f}", ha="center", va="bottom", fontsize=7.5)

    # 5. Downforce-to-Mass Ratio
    ax = axes[1, 1]
    bars = ax.bar(x, [r["df_per_kg"] for r in rows], 0.55, color=colors)
    ax.set_xticks(x); ax.set_xticklabels(labels, fontweight="bold")
    ax.set_ylabel("Downforce / Mass (N/kg)")
    ax.set_title("Aero-Structural Efficiency (N / kg)", fontweight="bold")
    ax.grid(axis="y", alpha=0.3)
    ax.set_ylim(0, max(r["df_per_kg"] for r in rows) * 1.22)
    for b, r in zip(bars, rows):
        ax.text(b.get_x() + b.get_width() / 2, b.get_height() + 0.4, f"{r['df_per_kg']:.1f}\n({r['mass_kg']:.1f} kg)", ha="center", va="bottom", fontsize=7.5)

    # 6. V1 Coarse vs Fine Sensitivity
    ax = axes[1, 2]
    v1 = rows[0]
    metrics_names = ["Downforce", "Drag", "Tip Defl.", "Pylon Stress"]
    coarse_vals = [100.0 * coarse_v1["downforce_N"] / v1["downforce_N"],
                   100.0 * coarse_v1["drag_N"] / v1["drag_N"],
                   100.0 * coarse_v1["tip_mm"] / v1["tip_mm"],
                   100.0 * coarse_v1["al_nom_mpa"] / v1["al_nom_mpa"]]
    fine_vals = [100.0, 100.0, 100.0, 100.0]
    xm = np.arange(len(metrics_names))
    ax.bar(xm - w / 2, coarse_vals, w, label="Coarse (2.18M CFD / 10k FEA)", color="#94a3b8")
    ax.bar(xm + w / 2, fine_vals, w, label="Fine (8.92M CFD / 23k FEA)", color="#1b4965")
    ax.axhline(100.0, color="#0f172a", ls=":", lw=0.9)
    ax.set_xticks(xm); ax.set_xticklabels(metrics_names, fontsize=8)
    ax.set_ylabel("% of Fine Grid Value")
    ax.set_title("V1 Mesh Sensitivity (Coarse vs Fine)", fontweight="bold")
    ax.set_ylim(0, 155)
    ax.grid(axis="y", alpha=0.3)
    ax.legend(fontsize=7.5, loc="upper right")

    fig.suptitle(
        "GT Swan-Neck Rear Wing One-Way FSI Trade Study (AK-Vortex 3D LBM-LES + Crucible-FEA Tet10, 200 km/h)",
        fontsize=12.5, fontweight="bold", y=0.98
    )
    plt.tight_layout(rect=[0, 0, 1, 0.95])
    out_path = OUT_IMG / "gt_wing_master_comparison.png"
    fig.savefig(out_path, dpi=300)
    plt.close(fig)
    print(f"Saved {out_path}")


def plot_slices_midspan_pylon():
    fig, axes = plt.subplots(4, 2, figsize=(13.5, 13.0), dpi=300)
    fig.patch.set_facecolor("#ffffff")
    cmap_vel = plt.get_cmap("jet").copy()
    cmap_vel.set_bad(color="#1e293b")

    for row_idx, (vkey, label, pylon_y) in enumerate(VARIANTS):
        snap = read_snapshot_3d_bin(AK_ROOT / f"output/3d_gt_wing_{vkey}/snapshot_3d.bin")
        nx, ny, nz = snap["nx"], snap["ny"], snap["nz"]
        dx, dy, dz = LX / nx, LY / ny, LZ / nz

        # Crop window in LBM coords: x in [0.40, 1.45] -> CAD [-0.20, 0.85], z in [0.0, 0.50]
        ix0 = max(0, int(0.40 / dx))
        ix1 = min(nx, int(1.45 / dx))
        iz0 = 0
        iz1 = min(nz, int(0.50 / dz))

        x_cad = np.linspace(ix0 * dx - X_SHIFT, ix1 * dx - X_SHIFT, ix1 - ix0)
        z_cad = np.linspace(iz0 * dz, iz1 * dz, iz1 - iz0)
        extent = [x_cad[0], x_cad[-1], z_cad[0], z_cad[-1]]

        iy_mid = 1  # just off Y=0 symmetry plane
        iy_pyl = min(ny - 1, max(0, int(round(pylon_y / dy))))

        for col_idx, (iy, stitle) in enumerate([(iy_mid, "Midspan (Y = 0)"), (iy_pyl, f"Pylon Station (Y = {pylon_y:.2f} m)")]):
            ax = axes[row_idx, col_idx]
            spd = snap["speed"][iz0:iz1, iy, ix0:ix1] / U_INFLOW_LAT
            u_sl = snap["u"][iz0:iz1, iy, ix0:ix1] / U_INFLOW_LAT
            w_sl = snap["w"][iz0:iz1, iy, ix0:ix1] / U_INFLOW_LAT
            sol = snap["solid"][iz0:iz1, iy, ix0:ix1] > 0

            spd_m = np.ma.masked_where(sol, spd)
            im = ax.imshow(spd_m, origin="lower", extent=extent, cmap=cmap_vel, vmin=0.0, vmax=1.55, aspect="auto")

            # Streamplot (zero velocity inside solid)
            u_st = np.where(sol, 0.0, u_sl)
            w_st = np.where(sol, 0.0, w_sl)
            xg, zg = np.meshgrid(x_cad, z_cad)
            ax.streamplot(xg, zg, u_st, w_st, density=1.3, color=(1, 1, 1, 0.55), linewidth=0.75, arrowsize=0.7)

            ax.set_title(f"{label} -- {stitle}", fontsize=9.5, fontweight="bold")
            if row_idx == 3:
                ax.set_xlabel("x_cad (m)")
            if col_idx == 0:
                ax.set_ylabel("z (m)")

    cbar_ax = fig.add_axes([0.92, 0.12, 0.018, 0.76])
    fig.colorbar(ScalarMappable(norm=Normalize(0.0, 1.55), cmap=cmap_vel), cax=cbar_ax, label="|V| / U_inf (jet)")
    fig.suptitle("Midspan & Pylon-Station Velocity Magnitude Slices (D3Q19 LBM-LES, jet)", fontsize=12.5, fontweight="bold", y=0.98)
    plt.subplots_adjust(left=0.07, right=0.90, top=0.93, bottom=0.06, hspace=0.28, wspace=0.15)
    out_path = OUT_IMG / "gt_wing_slices_midspan_pylon.png"
    fig.savefig(out_path, dpi=300)
    plt.close(fig)
    print(f"Saved {out_path}")


def integrate_3d_streamlines(snap, seeds_cad, n_steps=160, dt=0.008):
    nx, ny, nz = snap["nx"], snap["ny"], snap["nz"]
    dx, dy, dz = LX / nx, LY / ny, LZ / nz
    u, v, w, sol = snap["u"], snap["v"], snap["w"], snap["solid"]
    lines = []
    for sx, sy, sz in seeds_cad:
        pts = [[sx, sy, sz]]
        x, y, z = sx + X_SHIFT, sy, sz
        for _ in range(n_steps):
            ix = int(x / dx); iy = int(abs(y) / dy); iz = int(z / dz)
            if ix < 1 or ix >= nx - 1 or iy < 0 or iy >= ny - 1 or iz < 1 or iz >= nz - 1:
                break
            if sol[iz, iy, ix] != 0:
                break
            vx = float(u[iz, iy, ix]) / U_INFLOW_LAT
            vy = float(v[iz, iy, ix]) / U_INFLOW_LAT * (-1.0 if y < 0 else 1.0)
            vz = float(w[iz, iy, ix]) / U_INFLOW_LAT
            x += vx * dt; y += vy * dt; z += vz * dt
            pts.append([x - X_SHIFT, y, z])
        if len(pts) > 6:
            lines.append(np.array(pts))
    return lines


def plot_split_hero(vkey: str, label: str, out_name: str):
    snap = read_snapshot_3d_bin(AK_ROOT / f"output/3d_gt_wing_{vkey}/snapshot_3d.bin")
    surf = json.loads((AK_ROOT / f"output/3d_gt_wing_{vkey}/surface_cp.json").read_text())
    pts, disp, conn, vm_mpa = read_vtu_data(CR_ROOT / f"output/gt_wing_{vkey}/result.vtu")

    # CFD surface samples mirrored to Y <= 0
    samples = surf["samples"]
    cfd_x = np.array([s["x"] - X_SHIFT for s in samples])
    cfd_y = np.array([-s["y"] for s in samples])
    cfd_z = np.array([s["z"] for s in samples])
    cfd_cp = np.array([s["cp"] for s in samples])

    # FEA element centroids on Y >= 0 with 25x exaggerated deformation
    exag = 25.0
    pts_def = pts + exag * disp
    fea_c = pts_def[conn[:, :4]].mean(axis=1)

    # Streamline seeds on Y < 0 side (wingtip vortex + mid-wing wake)
    seeds = []
    for y_s in [-0.08, -0.25, -0.45, -0.62, -0.68, -0.70]:
        for z_s in [0.21, 0.24, 0.27]:
            seeds.append((-0.08, y_s, z_s))
    streamlines = integrate_3d_streamlines(snap, seeds)

    fig = plt.figure(figsize=(11.5, 6.8), dpi=300)
    fig.patch.set_facecolor("#0f172a")
    ax = fig.add_subplot(111, projection="3d")
    ax.set_facecolor("#0f172a")

    # Plot CFD half (Y <= 0)
    sc_cfd = ax.scatter(cfd_x, cfd_y, cfd_z, c=cfd_cp, cmap="RdBu_r", vmin=-1.5, vmax=1.0, s=2.2, alpha=0.88, depthshade=False)
    for ln in streamlines:
        ax.plot(ln[:, 0], ln[:, 1], ln[:, 2], color="#38bdf8", lw=0.9, alpha=0.75)

    # Plot FEA half (Y >= 0)
    vm_cap = max(8.0, float(np.percentile(vm_mpa, 99.5)))
    sc_fea = ax.scatter(fea_c[:, 0], fea_c[:, 1], fea_c[:, 2], c=vm_mpa, cmap="turbo", vmin=0.0, vmax=vm_cap, s=2.8, alpha=0.92, depthshade=False)

    ax.view_init(elev=22, azim=-132)
    ax.set_xlim(-0.25, 0.85)
    ax.set_ylim(-0.75, 0.75)
    ax.set_zlim(0.0, 0.45)
    ax.set_box_aspect([1.1, 1.5, 0.45])
    ax.set_axis_off()

    cb1 = fig.colorbar(sc_cfd, ax=ax, fraction=0.025, pad=0.02, location="left", shrink=0.62)
    cb1.set_label("CFD Surface Cp (Y <= 0)", color="#e2e8f0", fontsize=8.5)
    cb1.ax.yaxis.set_tick_params(color="#e2e8f0", labelcolor="#e2e8f0", labelsize=7.5)

    cb2 = fig.colorbar(sc_fea, ax=ax, fraction=0.025, pad=0.02, location="right", shrink=0.62)
    cb2.set_label("FEA von Mises [MPa] (Y >= 0, 25x Defl.)", color="#e2e8f0", fontsize=8.5)
    cb2.ax.yaxis.set_tick_params(color="#e2e8f0", labelcolor="#e2e8f0", labelsize=7.5)

    fig.suptitle(f"{label}: Coupled 3D CFD (Cp + Streamlines) | FEA (von Mises Stress)", color="#f8fafc", fontsize=12, fontweight="bold", y=0.94)
    out_path = OUT_IMG / out_name
    fig.savefig(out_path, dpi=300, facecolor="#0f172a")
    plt.close(fig)
    print(f"Saved {out_path}")


def plot_pylon_closeup():
    fig, axes = plt.subplots(1, 3, figsize=(15.0, 4.8), dpi=300)
    fig.patch.set_facecolor("#ffffff")
    compare = [
        ("v1_swept_baseline", "V1: Swept Baseline (Y=0.34 m)", 0.340),
        ("v3_wide_stance", "V3: Wide Stance (Y=0.49 m)", 0.490),
        ("v4_high_load_gurney", "V4: High-Load Gurney (Y=0.34 m)", 0.340),
    ]
    vmax = 10.0
    sc_ref = None
    for ax, (vkey, title, pylon_y) in zip(axes, compare):
        pts, disp, conn, vm_mpa = read_vtu_data(CR_ROOT / f"output/gt_wing_{vkey}/result.vtu")
        c = pts[conn[:, :4]].mean(axis=1)
        mask = (np.abs(c[:, 1] - pylon_y) <= 0.030) & ((c[:, 2] < 0.220) | (c[:, 0] < 0.005) | ((c[:, 2] > 0.255) & (c[:, 0] <= 0.165)))
        sc = ax.scatter(c[mask, 0], c[mask, 2], c=vm_mpa[mask], cmap="turbo", vmin=0.0, vmax=vmax, s=6.0, alpha=0.9)
        sc_ref = sc
        ax.set_aspect("equal")
        ax.set_xlim(-0.20, 0.17)
        ax.set_ylim(-0.01, 0.31)
        ax.set_title(title, fontsize=10, fontweight="bold")
        ax.set_xlabel("x (m)")
        ax.set_ylabel("z (m)")
        ax.grid(True, alpha=0.25)

    cbar_ax = fig.add_axes([0.92, 0.15, 0.015, 0.72])
    fig.colorbar(sc_ref, cax=cbar_ax, label="6061-T6 Pylon von Mises Stress (MPa)")
    fig.suptitle("Swan-Neck Pylon & Truss Pocket Load-Path Comparison (Crucible-FEA Tet10)", fontsize=12, fontweight="bold", y=0.98)
    plt.subplots_adjust(left=0.06, right=0.90, top=0.86, bottom=0.14, wspace=0.25)
    out_path = OUT_IMG / "gt_wing_pylon_stress_closeup.png"
    fig.savefig(out_path, dpi=300)
    plt.close(fig)
    print(f"Saved {out_path}")


def make_v4_turntable_gif():
    vkey = "v4_high_load_gurney"
    snap = read_snapshot_3d_bin(AK_ROOT / f"output/3d_gt_wing_{vkey}/snapshot_3d.bin")
    surf = json.loads((AK_ROOT / f"output/3d_gt_wing_{vkey}/surface_cp.json").read_text())
    samples = surf["samples"]
    # Subsample surface for fast crisp 36-frame rendering
    step_s = max(1, len(samples) // 3500)
    sub = samples[::step_s]
    sx = np.array([s["x"] - X_SHIFT for s in sub])
    sy = np.array([s["y"] for s in sub])
    sz = np.array([s["z"] for s in sub])
    scp = np.array([s["cp"] for s in sub])

    # Mirror full-wing surface
    fx = np.concatenate([sx, sx])
    fy = np.concatenate([sy, -sy])
    fz = np.concatenate([sz, sz])
    fcp = np.concatenate([scp, scp])

    seeds = []
    for y_s in [-0.69, -0.55, -0.34, -0.15, 0.15, 0.34, 0.55, 0.69]:
        for z_s in [0.22, 0.26]:
            seeds.append((-0.08, y_s, z_s))
    streamlines = integrate_3d_streamlines(snap, seeds, n_steps=140)

    frames = []
    for ang in range(0, 360, 15):
        fig = plt.figure(figsize=(8.0, 5.0), dpi=130)
        fig.patch.set_facecolor("#0f172a")
        ax = fig.add_subplot(111, projection="3d")
        ax.set_facecolor("#0f172a")
        ax.scatter(fx, fy, fz, c=fcp, cmap="RdBu_r", vmin=-1.6, vmax=1.0, s=2.2, alpha=0.85, depthshade=False)
        for ln in streamlines:
            ax.plot(ln[:, 0], ln[:, 1], ln[:, 2], color="#38bdf8", lw=1.0, alpha=0.78)
        ax.view_init(elev=22, azim=ang - 120)
        ax.set_xlim(-0.25, 0.85)
        ax.set_ylim(-0.75, 0.75)
        ax.set_zlim(0.0, 0.45)
        ax.set_box_aspect([1.1, 1.5, 0.45])
        ax.set_axis_off()
        ax.set_title("V4 High-Load Gurney (AoA 12 deg + 12 mm Gurney) -- 3D Cp & Wake Streamlines", color="#f8fafc", fontsize=9.5, fontweight="bold")
        fig.canvas.draw()
        buf = np.asarray(fig.canvas.buffer_rgba())
        frames.append(Image.fromarray(buf).convert("RGB"))
        plt.close(fig)

    out_gif = OUT_IMG / "gt_wing_v4_turntable.gif"
    frames[0].save(out_gif, save_all=True, append_images=frames[1:], duration=110, loop=0)
    print(f"Saved {out_gif}")


def main():
    OUT_IMG.mkdir(parents=True, exist_ok=True)
    rows, coarse_v1 = collect_metrics()
    (AK_ROOT / "output/gt_wing_fsi_master_metrics.json").write_text(
        json.dumps({"variants": rows, "v1_coarse": coarse_v1}, indent=2) + "\n"
    )
    plot_master_comparison(rows, coarse_v1)
    plot_slices_midspan_pylon()
    plot_pylon_closeup()
    for vkey, label, _ in VARIANTS:
        short = vkey.split("_")[0]
        plot_split_hero(vkey, label, f"gt_wing_split_hero_{short}.png")
    make_v4_turntable_gif()


if __name__ == "__main__":
    main()
