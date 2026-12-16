#!/usr/bin/env python3
"""Render CrucibleFEA-style 3-panel static 3D surface triptych PNGs for all 11 3D CFD case studies."""

import json
import os
import numpy as np
import matplotlib
matplotlib.use("Agg")
import matplotlib.pyplot as plt
from matplotlib import cm, colors
from mpl_toolkits.mplot3d.art3d import Poly3DCollection

plt.rcParams["font.family"] = "serif"
plt.rcParams["mathtext.fontset"] = "dejavuserif"

DATA_DIR = "web/public/assets/data/cases3d"
OUT_DIR = "web/public/assets/images/cases3d"


def load_mesh(case_id: str, cutaway_tesla: bool = False):
    path = os.path.join(DATA_DIR, f"{case_id}_mesh.json")
    with open(path, "r") as f:
        d = json.load(f)
    verts = np.asarray(d["vertices"], dtype=np.float64)
    tris_idx = np.asarray(d["triangles"], dtype=np.int64).reshape(-1, 3)

    if cutaway_tesla:
        # Expose internal 4-stage teardrop channel by removing top sealing slab (z > 0.72)
        # and outer perimeter box faces (y < 0.02 or y > 0.98 or x < 0.23 or x > 2.17)
        tri_pts = verts[tris_idx]
        cent = tri_pts.mean(axis=1)
        keep = (
            (cent[:, 2] <= 0.72)
            & (cent[:, 1] >= 0.02)
            & (cent[:, 1] <= 0.98)
            & (cent[:, 0] >= 0.23)
            & (cent[:, 0] <= 2.17)
        )
        tris_idx = tris_idx[keep]

    # Map CFD (x, y_up, z_span) -> Matplotlib 3D:
    # For Tesla valve, keep (x, y, z) so top-down view looks straight into the Z-extruded channel
    if cutaway_tesla:
        v_mpl = verts
    else:
        v_mpl = np.column_stack([verts[:, 0], verts[:, 2], verts[:, 1]])
    return v_mpl, tris_idx, d["fields"], d.get("is_compressible", False)


def render_panel(ax, v_mpl, tris_idx, vertex_vals, cmap_name: str, title: str, cbar_label: str,
                 elev: float, azim: float, symmetric_zero: bool = False):
    tri_pts = v_mpl[tris_idx]
    tri_vals = vertex_vals[tris_idx].mean(axis=1)

    if symmetric_zero:
        vlim = max(abs(float(np.percentile(tri_vals, 2))), abs(float(np.percentile(tri_vals, 98))), 1e-3)
        vmin, vmax = -vlim, vlim
    else:
        vmin = float(np.percentile(tri_vals, 1))
        vmax = float(np.percentile(tri_vals, 99))
        if vmax - vmin < 1e-6:
            vmax = vmin + 1e-3

    norm = colors.Normalize(vmin=vmin, vmax=vmax, clip=True)
    cmap = cm.get_cmap(cmap_name)
    rgba = cmap(norm(tri_vals))

    # Subtle Lambertian directional shading for crisp 3D depth
    v0 = tri_pts[:, 0, :]
    v1 = tri_pts[:, 1, :]
    v2 = tri_pts[:, 2, :]
    n = np.cross(v1 - v0, v2 - v0)
    n_len = np.linalg.norm(n, axis=1, keepdims=True)
    n_hat = np.divide(n, np.maximum(n_len, 1e-12))
    light_dir = np.array([0.45, -0.55, 0.70])
    light_dir /= np.linalg.norm(light_dir)
    shade = 0.68 + 0.32 * np.clip(np.abs(n_hat @ light_dir), 0.0, 1.0)
    rgba[:, :3] = np.clip(rgba[:, :3] * shade[:, None], 0.0, 1.0)

    poly = Poly3DCollection(tri_pts, facecolors=rgba, edgecolors="none", antialiased=False, shade=False)
    ax.add_collection3d(poly)

    mn = v_mpl.min(axis=0)
    mx = v_mpl.max(axis=0)
    span = np.maximum(mx - mn, 1e-3)
    pad = span * 0.06
    ax.set_xlim(mn[0] - pad[0], mx[0] + pad[0])
    ax.set_ylim(mn[1] - pad[1], mx[1] + pad[1])
    ax.set_zlim(mn[2] - pad[2], mx[2] + pad[2])
    ax.set_box_aspect(span)
    ax.view_init(elev=elev, azim=azim)
    ax.set_axis_off()
    ax.set_title(title, fontsize=11, fontweight="bold", pad=6, color="#141413")

    sm = cm.ScalarMappable(cmap=cmap, norm=norm)
    sm.set_array([])
    cbar = plt.colorbar(sm, ax=ax, fraction=0.042, pad=0.02, shrink=0.76)
    cbar.set_label(cbar_label, fontsize=8.5, color="#3F3E3B")
    cbar.ax.tick_params(labelsize=7.5, colors="#3F3E3B")


def render_triptych(out_name: str, panels: list[dict]):
    fig = plt.figure(figsize=(15.0, 4.4), dpi=300, facecolor="white")
    for idx, p in enumerate(panels):
        ax = fig.add_subplot(1, 3, idx + 1, projection="3d", facecolor="white")
        v_mpl, tris_idx, fields, _ = load_mesh(p["case_id"], cutaway_tesla=p.get("cutaway_tesla", False))
        vals = np.asarray(fields[p["field"]], dtype=np.float64)
        render_panel(
            ax=ax,
            v_mpl=v_mpl,
            tris_idx=tris_idx,
            vertex_vals=vals,
            cmap_name=p["cmap"],
            title=p["title"],
            cbar_label=p["label"],
            elev=p["elev"],
            azim=p["azim"],
            symmetric_zero=(p["field"] == "cp"),
        )
    plt.subplots_adjust(left=0.01, right=0.94, top=0.90, bottom=0.04, wspace=0.14)
    os.makedirs(OUT_DIR, exist_ok=True)
    out_path = os.path.join(OUT_DIR, out_name)
    plt.savefig(out_path, dpi=300, facecolor="white")
    plt.close(fig)
    print(f"Rendered {out_path}")


if __name__ == "__main__":
    specs = [
        (
            "reentry_capsule_triptych3d.png",
            [
                {"case_id": "3d_reentry_capsule_a15", "field": "speed", "cmap": "inferno", "title": "(a) AoA 15 deg: Local Mach", "label": "Local Mach", "elev": 22, "azim": -55},
                {"case_id": "3d_reentry_capsule_a15", "field": "cp", "cmap": "RdBu_r", "title": "(b) AoA 15 deg: Surface Cp", "label": "Surface Cp", "elev": 22, "azim": -55},
                {"case_id": "3d_reentry_capsule_a0", "field": "speed", "cmap": "inferno", "title": "(c) AoA 0 deg: Local Mach", "label": "Local Mach", "elev": 22, "azim": -55},
            ],
        ),
        (
            "dsi_sduct_triptych3d.png",
            [
                {"case_id": "3d_dsi_sduct_vg", "field": "speed", "cmap": "inferno", "title": "(a) VG Intake: Local Mach", "label": "Local Mach", "elev": 24, "azim": -52},
                {"case_id": "3d_dsi_sduct_vg", "field": "cp", "cmap": "RdBu_r", "title": "(b) VG Intake: Surface Cp", "label": "Surface Cp", "elev": 24, "azim": -52},
                {"case_id": "3d_dsi_sduct_baseline", "field": "speed", "cmap": "inferno", "title": "(c) Baseline: Local Mach", "label": "Local Mach", "elev": 24, "azim": -52},
            ],
        ),
        (
            "venturi_diffuser_triptych3d.png",
            [
                {"case_id": "3d_venturi_diffuser_straked", "field": "speed", "cmap": "turbo", "title": "(a) Straked Venturi: Flow Speed", "label": "Speed (l.u.)", "elev": -26, "azim": -52},
                {"case_id": "3d_venturi_diffuser_straked", "field": "cp", "cmap": "RdBu_r", "title": "(b) Straked Venturi: Surface Cp", "label": "Surface Cp", "elev": -26, "azim": -52},
                {"case_id": "3d_venturi_diffuser_baseline", "field": "cp", "cmap": "RdBu_r", "title": "(c) Flat Floor: Surface Cp", "label": "Surface Cp", "elev": -26, "azim": -52},
            ],
        ),
        (
            "tesla_valve_triptych3d.png",
            [
                {"case_id": "3d_tesla_valve_forward", "field": "speed", "cmap": "turbo", "title": "(a) Forward Flow: Speed", "label": "Speed (l.u.)", "elev": 76, "azim": -90, "cutaway_tesla": True},
                {"case_id": "3d_tesla_valve_reverse", "field": "speed", "cmap": "turbo", "title": "(b) Reverse Blocking: Speed", "label": "Speed (l.u.)", "elev": 76, "azim": -90, "cutaway_tesla": True},
                {"case_id": "3d_tesla_valve_reverse", "field": "pressure", "cmap": "viridis", "title": "(c) Reverse: Static Pressure", "label": "Pressure (l.u.)", "elev": 76, "azim": -90, "cutaway_tesla": True},
            ],
        ),
        (
            "rear_wing_drs_triptych3d.png",
            [
                {"case_id": "3d_rear_wing_drs_closed", "field": "speed", "cmap": "turbo", "title": "(a) DRS Closed (28 deg): Speed", "label": "Speed (l.u.)", "elev": 24, "azim": -50},
                {"case_id": "3d_rear_wing_drs_closed", "field": "cp", "cmap": "RdBu_r", "title": "(b) DRS Closed: Surface Cp", "label": "Surface Cp", "elev": 24, "azim": -50},
                {"case_id": "3d_rear_wing_drs_open", "field": "cp", "cmap": "RdBu_r", "title": "(c) DRS Open (4 deg): Surface Cp", "label": "Surface Cp", "elev": 24, "azim": -50},
            ],
        ),
        (
            "uav_wing_winglet_triptych3d.png",
            [
                {"case_id": "3d_uav_wing_winglet", "field": "speed", "cmap": "turbo", "title": "(a) Flow Speed |V|", "label": "Speed (l.u.)", "elev": 26, "azim": -48},
                {"case_id": "3d_uav_wing_winglet", "field": "cp", "cmap": "RdBu_r", "title": "(b) Surface Pressure Cp", "label": "Surface Cp", "elev": 26, "azim": -48},
                {"case_id": "3d_uav_wing_winglet", "field": "pressure", "cmap": "viridis", "title": "(c) Static Pressure", "label": "Pressure (l.u.)", "elev": 26, "azim": -48},
            ],
        ),
        (
            "ducted_fan_shroud_triptych3d.png",
            [
                {"case_id": "3d_ducted_fan_shroud", "field": "speed", "cmap": "turbo", "title": "(a) Flow Speed |V|", "label": "Speed (l.u.)", "elev": 24, "azim": -52},
                {"case_id": "3d_ducted_fan_shroud", "field": "cp", "cmap": "RdBu_r", "title": "(b) Surface Pressure Cp", "label": "Surface Cp", "elev": 24, "azim": -52},
                {"case_id": "3d_ducted_fan_shroud", "field": "pressure", "cmap": "viridis", "title": "(c) Static Pressure", "label": "Pressure (l.u.)", "elev": 24, "azim": -52},
            ],
        ),
        (
            "finned_actuator_triptych3d.png",
            [
                {"case_id": "3d_finned_actuator", "field": "speed", "cmap": "turbo", "title": "(a) Flow Speed |V|", "label": "Speed (l.u.)", "elev": 24, "azim": -52},
                {"case_id": "3d_finned_actuator", "field": "cp", "cmap": "RdBu_r", "title": "(b) Surface Pressure Cp", "label": "Surface Cp", "elev": 24, "azim": -52},
                {"case_id": "3d_finned_actuator", "field": "pressure", "cmap": "viridis", "title": "(c) Static Pressure", "label": "Pressure (l.u.)", "elev": 24, "azim": -52},
            ],
        ),
        (
            "titanium_grid_fin_triptych3d.png",
            [
                {"case_id": "3d_titanium_grid_fin_m25", "field": "speed", "cmap": "inferno", "title": "(a) Ma = 2.5 Local Mach", "label": "Local Mach", "elev": 28, "azim": -52},
                {"case_id": "3d_titanium_grid_fin_m25", "field": "cp", "cmap": "RdBu_r", "title": "(b) Surface Pressure Cp", "label": "Surface Cp", "elev": 28, "azim": -52},
                {"case_id": "3d_titanium_grid_fin_m25", "field": "pressure", "cmap": "viridis", "title": "(c) Static Pressure", "label": "Pressure (l.u.)", "elev": 28, "azim": -52},
            ],
        ),
        (
            "bench_3d_sphere_triptych3d.png",
            [
                {"case_id": "bench_3d_sphere_stl_re100", "field": "speed", "cmap": "turbo", "title": "(a) Flow Speed |V|", "label": "Speed (l.u.)", "elev": 24, "azim": -52},
                {"case_id": "bench_3d_sphere_stl_re100", "field": "cp", "cmap": "RdBu_r", "title": "(b) Surface Pressure Cp", "label": "Surface Cp", "elev": 24, "azim": -52},
                {"case_id": "bench_3d_sphere_stl_re100", "field": "pressure", "cmap": "viridis", "title": "(c) Static Pressure", "label": "Pressure (l.u.)", "elev": 24, "azim": -52},
            ],
        ),
        (
            "bench_3d_ahmed_triptych3d.png",
            [
                {"case_id": "bench_3d_ahmed_25deg", "field": "speed", "cmap": "turbo", "title": "(a) Flow Speed |V|", "label": "Speed (l.u.)", "elev": 24, "azim": -52},
                {"case_id": "bench_3d_ahmed_25deg", "field": "cp", "cmap": "RdBu_r", "title": "(b) Surface Pressure Cp", "label": "Surface Cp", "elev": 24, "azim": -52},
                {"case_id": "bench_3d_ahmed_25deg", "field": "pressure", "cmap": "viridis", "title": "(c) Static Pressure", "label": "Pressure (l.u.)", "elev": 24, "azim": -52},
            ],
        ),
    ]

    for fname, panels in specs:
        render_triptych(fname, panels)
    print("ALL 11 3D TRIPTYCHS RENDERED.")
