#!/usr/bin/env python3
"""Analyze baffled vs. unbaffled 3D LBM cold-flow water injector simulations,
compute per-port mass-flow uniformity across all 49 orifices, export CrucibleFEA
FSI surface loads, and render a 300-DPI publication comparison figure.
"""

import json
import math
import os
import struct
import numpy as np
import matplotlib
matplotlib.use("Agg")
import matplotlib.pyplot as plt


# Physical cold-flow water properties (20 C)
RHO_WATER = 998.0  # kg/m^3
M_DOT_TARGET = 4.5  # kg/s
D_INLET = 0.032  # m
A_INLET = math.pi * (D_INLET * 0.5) ** 2  # 8.0425e-4 m^2
U_INLET_PHYS = M_DOT_TARGET / (RHO_WATER * A_INLET)  # ~5.607 m/s

D_ORIF = 0.0028  # m
A_ORIF_SINGLE = math.pi * (D_ORIF * 0.5) ** 2
N_ORIF = 49
A_ORIF_TOTAL = N_ORIF * A_ORIF_SINGLE

# Domain dimensions & CAD-to-solver transform
LX, LY, LZ = 0.127, 0.124, 0.124  # m
# Solver coordinates:
#   x_s = 0.102 - z_cad  (x_s=0 is z_cad=102mm inlet; x_s=0.127 is z_cad=-25mm outlet)
#   y_s = y_cad + 0.062
#   z_s = x_cad + 0.062


def read_snapshot_3d_bin(path: str):
    """Read V3D1 binary 3D snapshot."""
    with open(path, "rb") as f:
        magic = f.read(4)
        if magic != b"V3D1":
            raise ValueError(f"Unexpected magic {magic!r} in {path}")
        nx, ny, nz = struct.unpack("<3I", f.read(12))
        step = struct.unpack("<Q", f.read(8))[0]
        n = nx * ny * nz
        u = np.fromfile(f, dtype="<f4", count=n).reshape((nz, ny, nx))
        v = np.fromfile(f, dtype="<f4", count=n).reshape((nz, ny, nx))
        w = np.fromfile(f, dtype="<f4", count=n).reshape((nz, ny, nx))
        speed = np.fromfile(f, dtype="<f4", count=n).reshape((nz, ny, nx))
        rho = np.fromfile(f, dtype="<f4", count=n).reshape((nz, ny, nx))
        pressure = np.fromfile(f, dtype="<f4", count=n).reshape((nz, ny, nx))
        solid = np.fromfile(f, dtype=np.uint8, count=n).reshape((nz, ny, nx))
    return {
        "nx": nx,
        "ny": ny,
        "nz": nz,
        "step": step,
        "u": u,
        "v": v,
        "w": w,
        "speed": speed,
        "rho": rho,
        "pressure": pressure,
        "solid": solid,
    }


def orifice_centers_cad_m():
    """Return list of (ring_name, x_cad_m, y_cad_m) for all 49 orifices."""
    ports = [("Center", 0.0, 0.0)]
    rings = [
        ("Ring 1 (r=20mm)", 0.020, 8),
        ("Ring 2 (r=36mm)", 0.036, 16),
        ("Ring 3 (r=50mm)", 0.050, 24),
    ]
    for rname, radius, count in rings:
        for k in range(count):
            theta = 2.0 * math.pi * k / count
            ports.append((rname, radius * math.cos(theta), radius * math.sin(theta)))
    return ports


def analyze_case(case_dir: str, label: str, u_in_lat: float = 0.02):
    """Compute mass conservation, delta-P, Cd, and 49-port uniformity."""
    with open(os.path.join(case_dir, "meta.json")) as f:
        meta = json.load(f)
    snap = read_snapshot_3d_bin(os.path.join(case_dir, "snapshot_3d.bin"))

    nx, ny, nz = snap["nx"], snap["ny"], snap["nz"]
    dx = LX / nx
    dy = LY / ny
    dz = LZ / nz
    cell_area = dy * dz

    fluid = snap["solid"] == 0
    vel_scale = U_INLET_PHYS / u_in_lat
    dp_scale = RHO_WATER * (vel_scale ** 2)

    # Inlet (x=2) and outlet (x=nx-3) flux & pressure
    ix_in = 2
    ix_out = nx - 3
    in_mask = fluid[:, :, ix_in]
    out_mask = fluid[:, :, ix_out]

    q_in_phys = float(np.sum(snap["u"][:, :, ix_in][in_mask]) * vel_scale * cell_area)
    q_out_phys = float(np.sum(snap["u"][:, :, ix_out][out_mask]) * vel_scale * cell_area)
    m_in = RHO_WATER * q_in_phys
    m_out = RHO_WATER * q_out_phys

    p_in_lat = float(np.mean(snap["pressure"][:, :, ix_in][in_mask]))
    p_out_lat = float(np.mean(snap["pressure"][:, :, ix_out][out_mask]))
    dp_lat = p_in_lat - p_out_lat
    dp_pa = dp_lat * dp_scale
    dp_bar = dp_pa / 1e5

    # Effective Cd: m_dot = Cd * A_orif_total * sqrt(2 * rho * dP)
    cd_eff = m_in / (A_ORIF_TOTAL * math.sqrt(max(2.0 * RHO_WATER * max(dp_pa, 1.0), 1.0)))

    # Mid-plate plane (z_cad = 7 mm -> x_s = 0.102 - 0.007 = 0.095 m)
    ix_mid = int(round((0.095 / LX) * nx - 0.5))
    ix_mid = max(0, min(nx - 1, ix_mid))
    u_mid = snap["u"][:, :, ix_mid] * vel_scale
    f_mid = fluid[:, :, ix_mid]

    # Coordinate grids for (z_idx, y_idx)
    y_coords = (np.arange(ny) + 0.5) * dy  # m
    z_coords = (np.arange(nz) + 0.5) * dz  # m
    zz, yy = np.meshgrid(z_coords, y_coords, indexing="ij")

    ports = orifice_centers_cad_m()
    port_flows = []
    search_r = 0.0030  # 3.0 mm capture radius around 1.4 mm orifice radius (captures full bore)
    for ring_name, x_cad, y_cad in ports:
        y_s_target = y_cad + 0.062
        z_s_target = x_cad + 0.062
        dist2 = (yy - y_s_target) ** 2 + (zz - z_s_target) ** 2
        mask = f_mid & (dist2 <= search_r ** 2)
        m_port = float(np.sum(u_mid[mask]) * RHO_WATER * cell_area)
        port_flows.append({
            "ring": ring_name,
            "x_cad_mm": x_cad * 1000.0,
            "y_cad_mm": y_cad * 1000.0,
            "m_dot_kg_s": m_port,
            "cells": int(np.sum(mask)),
        })

    m_ports = np.array([p["m_dot_kg_s"] for p in port_flows])
    m_ports_sum = float(np.sum(m_ports))
    m_mean = float(np.mean(m_ports))
    rms_maldist_pct = float(np.sqrt(np.mean(((m_ports - m_mean) / max(m_mean, 1e-12)) ** 2)) * 100.0)
    max_min_ratio = float(np.max(m_ports) / max(np.min(m_ports), 1e-12))

    # Ring averages
    ring_stats = {}
    for rname in ["Center", "Ring 1 (r=20mm)", "Ring 2 (r=36mm)", "Ring 3 (r=50mm)"]:
        vals = [p["m_dot_kg_s"] for p in port_flows if p["ring"] == rname]
        ring_stats[rname] = {
            "count": len(vals),
            "mean_kg_s": float(np.mean(vals)),
            "min_kg_s": float(np.min(vals)),
            "max_kg_s": float(np.max(vals)),
            "norm_pct": float(np.mean(vals) / max(m_mean, 1e-12) * 100.0),
        }

    mass_err_in_out_pct = abs(m_out - m_in) / max(m_in, 1e-12) * 100.0
    mass_err_in_ports_pct = abs(m_ports_sum - m_in) / max(m_in, 1e-12) * 100.0

    summary = {
        "label": label,
        "meta": meta,
        "m_in_kg_s": m_in,
        "m_ports_sum_kg_s": m_ports_sum,
        "m_out_kg_s": m_out,
        "mass_err_in_out_pct": mass_err_in_out_pct,
        "mass_err_in_ports_pct": mass_err_in_ports_pct,
        "dp_pa": dp_pa,
        "dp_bar": dp_bar,
        "cd_eff": cd_eff,
        "max_speed_phys_m_s": float(meta["max_speed"] * vel_scale),
        "rms_maldistribution_pct": rms_maldist_pct,
        "max_min_port_ratio": max_min_ratio,
        "ring_stats": ring_stats,
        "port_flows": port_flows,
        "snap": snap,
        "vel_scale": vel_scale,
        "dp_scale": dp_scale,
        "p_out_lat": p_out_lat,
    }
    return summary


def export_fsi_loads(case_dir: str, summary: dict, extra_out_path: str = None):
    """Transform surface_cp.json to CAD meters (Z-up) and physical Pascals for CrucibleFEA."""
    surf_path = os.path.join(case_dir, "surface_cp.json")
    with open(surf_path) as f:
        surf = json.load(f)

    p_out_lat = summary["p_out_lat"]
    dp_scale = summary["dp_scale"]

    fsi_samples = []
    f_axial_n = 0.0
    faceplate_pressures = []

    for s in surf["samples"]:
        # Solver -> CAD meters:
        #   x_cad = z_s - 0.062
        #   y_cad = y_s - 0.062
        #   z_cad = 0.102 - x_s
        x_cad = s["z"] - 0.062
        y_cad = s["y"] - 0.062
        z_cad = 0.102 - s["x"]
        # Outward fluid-to-solid normal (in surface_cp.json, n points from solid into fluid)
        nx_cad = s["nz"]
        ny_cad = s["ny"]
        nz_cad = -s["nx"]

        p_gauge_pa = (s["pressure"] - p_out_lat) * dp_scale
        area = s["area"]
        # Pressure force on solid in -n direction: F_z = -p * nz * A
        f_axial_n += -p_gauge_pa * nz_cad * area

        # Track plenum-side faceplate pressure (z_cad ~ 0.014 m, nz_cad > 0.5)
        if 0.012 <= z_cad <= 0.016 and nz_cad > 0.5:
            faceplate_pressures.append(p_gauge_pa)

        fsi_samples.append({
            "x": round(x_cad, 6),
            "y": round(y_cad, 6),
            "z": round(z_cad, 6),
            "nx": round(nx_cad, 4),
            "ny": round(ny_cad, 4),
            "nz": round(nz_cad, 4),
            "area": area,
            "p_gauge_pa": round(p_gauge_pa, 2),
        })

    # Annular O-ring pressure zone (R = 60 mm to R = 66 mm at z_cad = 14 mm)
    mean_plenum_p = float(np.mean(faceplate_pressures)) if faceplate_pressures else summary["dp_pa"]
    area_oring_annulus = math.pi * (0.066 ** 2 - 0.060 ** 2)
    f_oring_annulus_n = mean_plenum_p * area_oring_annulus

    payload = {
        "schema": "ak-vortex-fsi-v1",
        "case_id": summary["meta"]["case_id"],
        "coordinate_frame": "CAD_SI_meters_Z_up",
        "fluid": "water_20C",
        "mass_flow_kg_s": round(summary["m_in_kg_s"], 4),
        "delta_p_pa": round(summary["dp_pa"], 2),
        "mean_plenum_pressure_pa": round(mean_plenum_p, 2),
        "integrated_axial_fluid_force_n": round(f_axial_n, 2),
        "oring_annulus_r60_to_r66_force_n": round(f_oring_annulus_n, 2),
        "sample_count": len(fsi_samples),
        "samples": fsi_samples,
    }

    out_path = os.path.join(case_dir, "fsi_surface_loads.json")
    with open(out_path, "w") as f:
        json.dump(payload, f)
    if extra_out_path:
        with open(extra_out_path, "w") as f:
            json.dump(payload, f)
    return payload


def plot_comparison(baffled: dict, unbaffled: dict, out_png: str):
    """Generate 300-DPI 2x2 comparison figure (jet colormap for velocity, RdBu_r for pressure)."""
    fig, axes = plt.subplots(2, 2, figsize=(13, 10), dpi=300)

    # Mid-plane slice at z_s = nz // 2 (x_cad = 0)
    for col, res in enumerate([baffled, unbaffled]):
        snap = res["snap"]
        nz = snap["nz"]
        iz = nz // 2
        speed_phys = snap["speed"][iz, :, :].T * res["vel_scale"]  # (nx, ny) -> transpose for (x_cad, z_cad)
        p_phys_bar = (snap["pressure"][iz, :, :].T - res["p_out_lat"]) * res["dp_scale"] / 1e5
        solid_slice = snap["solid"][iz, :, :].T != 0

        # Transpose so horizontal is Y_cad [-62, 62] mm, vertical is Z_cad [-25, 102] mm
        # x_s goes 0..nx-1 (Z_cad 102 -> -25), y_s goes 0..ny-1 (Y_cad -62 -> +62)
        speed_masked = np.ma.masked_where(solid_slice, speed_phys)
        p_masked = np.ma.masked_where(solid_slice, p_phys_bar)

        extent = [-62.0, 62.0, -25.0, 102.0]  # [y_min, y_max, z_min, z_max]

        ax_v = axes[0, col]
        cmap_jet = plt.get_cmap("jet").copy()
        cmap_jet.set_bad(color="#22252a")
        im_v = ax_v.imshow(
            speed_masked,
            origin="upper",
            extent=extent,
            cmap=cmap_jet,
            vmin=0.0,
            vmax=max(baffled["max_speed_phys_m_s"], unbaffled["max_speed_phys_m_s"]) * 0.9,
            aspect="equal",
        )
        ax_v.set_title(f"{res['label']} -- Velocity Magnitude (m/s)", fontsize=11, fontweight="bold")
        ax_v.set_xlabel("Radial Position Y (mm)")
        ax_v.set_ylabel("Axial Position Z (mm)")
        fig.colorbar(im_v, ax=ax_v, fraction=0.046, pad=0.04, label="|U| (m/s)")

        ax_p = axes[1, col]
        cmap_p = plt.get_cmap("RdBu_r").copy()
        cmap_p.set_bad(color="#22252a")
        p_vmax = max(baffled["dp_bar"], unbaffled["dp_bar"]) * 1.1
        im_p = ax_p.imshow(
            p_masked,
            origin="upper",
            extent=extent,
            cmap=cmap_p,
            vmin=-0.2,
            vmax=p_vmax,
            aspect="equal",
        )
        ax_p.set_title(f"{res['label']} -- Gauge Pressure (bar)", fontsize=11, fontweight="bold")
        ax_p.set_xlabel("Radial Position Y (mm)")
        ax_p.set_ylabel("Axial Position Z (mm)")
        fig.colorbar(im_p, ax=ax_p, fraction=0.046, pad=0.04, label="P_gauge (bar)")

    fig.suptitle(
        "Liquid Rocket Injector Manifold Cold-Flow CFD (256x248x248 Metal GPU LBM, Water m_dot = 4.5 kg/s)",
        fontsize=13,
        fontweight="bold",
        y=0.98,
    )
    plt.tight_layout(rect=[0, 0, 1, 0.95])
    fig.savefig(out_png, dpi=300)
    plt.close(fig)

    # Also save radial port-uniformity bar chart
    fig2, ax2 = plt.subplots(figsize=(8, 4.5), dpi=300)
    rings = ["Center", "Ring 1 (r=20mm)", "Ring 2 (r=36mm)", "Ring 3 (r=50mm)"]
    x_pos = np.arange(len(rings))
    w = 0.35
    b_vals = [baffled["ring_stats"][r]["norm_pct"] for r in rings]
    u_vals = [unbaffled["ring_stats"][r]["norm_pct"] for r in rings]

    ax2.bar(x_pos - w / 2, b_vals, width=w, label=f"Baffled (RMS maldist: {baffled['rms_maldistribution_pct']:.1f}%)", color="#1f77b4")
    ax2.bar(x_pos + w / 2, u_vals, width=w, label=f"Unbaffled (RMS maldist: {unbaffled['rms_maldistribution_pct']:.1f}%)", color="#d62728")
    ax2.axhline(100.0, color="black", linestyle="--", linewidth=1.0, label="Ideal Uniform (100%)")
    ax2.set_xticks(x_pos)
    ax2.set_xticklabels(rings)
    ax2.set_ylabel("Normalized Port Mass Flow (% of Mean)")
    ax2.set_title("49-Port Orifice Flow Uniformity by Radial Ring", fontweight="bold")
    ax2.legend()
    ax2.grid(axis="y", alpha=0.3)
    plt.tight_layout()
    ring_png = out_png.replace(".png", "_rings.png")
    fig2.savefig(ring_png, dpi=300)
    plt.close(fig2)


def trilinear_sample_3d(field: np.ndarray, x: float, y: float, z: float) -> float:
    nz, ny, nx = field.shape
    fx = np.clip(x / LX * nx - 0.5, 0.0, nx - 1.001)
    fy = np.clip(y / LY * ny - 0.5, 0.0, ny - 1.001)
    fz = np.clip(z / LZ * nz - 0.5, 0.0, nz - 1.001)
    x0, y0, z0 = int(fx), int(fy), int(fz)
    tx, ty, tz = fx - x0, fy - y0, fz - z0
    x1, y1, z1 = min(x0 + 1, nx - 1), min(y0 + 1, ny - 1), min(z0 + 1, nz - 1)
    c00 = field[z0, y0, x0] * (1 - tx) + field[z0, y0, x1] * tx
    c10 = field[z0, y1, x0] * (1 - tx) + field[z0, y1, x1] * tx
    c01 = field[z1, y0, x0] * (1 - tx) + field[z1, y0, x1] * tx
    c11 = field[z1, y1, x0] * (1 - tx) + field[z1, y1, x1] * tx
    return float((c00 * (1 - ty) + c10 * ty) * (1 - tz) + (c01 * (1 - ty) + c11 * ty) * tz)


def export_web_mesh_json(baffled: dict, stl_path: str, out_json_path: str, u_in_lat: float = 0.02):
    """Export cutaway 3D fluid-domain mesh, downsampled slice, and streamlines for CfdViewport."""
    snap = baffled["snap"]
    meta = baffled["meta"]
    u_arr, v_arr, w_arr = snap["u"], snap["v"], snap["w"]
    spd_arr, p_arr, solid_arr = snap["speed"], snap["pressure"], snap["solid"]
    nx, ny, nz = snap["nx"], snap["ny"], snap["nz"]

    with open("output/3d_rocket_injector_baffled/surface_cp.json") as f:
        surf = json.load(f)
    p_inf = float(surf["p_inf"])
    q_inf = max(float(surf["q_inf"]), 1e-8)
    cp_arr = (p_arr - p_inf) / q_inf

    # Propagate fluid values 2 cells into solid boundary for smooth vertex sampling
    cp_fluid = cp_arr.copy()
    spd_fluid = spd_arr.copy()
    p_fluid = p_arr.copy()
    for _ in range(2):
        for dz_s, dy_s, dx_s in [(1,0,0),(-1,0,0),(0,1,0),(0,-1,0),(0,0,1),(0,0,-1)]:
            shifted_solid = np.roll(solid_arr, shift=(dz_s, dy_s, dx_s), axis=(0, 1, 2))
            fill_mask = (solid_arr > 0) & (shifted_solid == 0)
            cp_fluid[fill_mask] = np.roll(cp_fluid, shift=(dz_s, dy_s, dx_s), axis=(0, 1, 2))[fill_mask]
            spd_fluid[fill_mask] = np.roll(spd_fluid, shift=(dz_s, dy_s, dx_s), axis=(0, 1, 2))[fill_mask]
            p_fluid[fill_mask] = np.roll(p_fluid, shift=(dz_s, dy_s, dx_s), axis=(0, 1, 2))[fill_mask]

    # Read binary STL and transform to solver coordinates: (-z, y, x) * 0.001 + [0.102, 0.062, 0.062]
    with open(stl_path, "rb") as f:
        f.read(80)
        n_tris = struct.unpack("<I", f.read(4))[0]
        raw = np.fromfile(f, dtype=np.dtype([("n", "<3f4"), ("v0", "<3f4"), ("v1", "<3f4"), ("v2", "<3f4"), ("attr", "<u2")]), count=n_tris)

    def xform(pts):
        out = np.empty_like(pts, dtype=np.float64)
        out[:, 0] = -pts[:, 2] * 0.001 + 0.102
        out[:, 1] = pts[:, 1] * 0.001 + 0.062
        out[:, 2] = pts[:, 0] * 0.001 + 0.062
        return out

    v0s = xform(raw["v0"])
    v1s = xform(raw["v1"])
    v2s = xform(raw["v2"])

    # Keep cutaway half-shell (z_s <= 0.0625 m) so internal dome, baffle, and 49 orifices are visible
    keep = (v0s[:, 2] <= 0.0625) & (v1s[:, 2] <= 0.0625) & (v2s[:, 2] <= 0.0625)
    v0s, v1s, v2s = v0s[keep], v1s[keep], v2s[keep]

    vert_map = {}
    vertices = []
    vert_normals = []
    triangles = []
    edge_set = set()
    edges = []

    for a, b, c in zip(v0s, v1s, v2s):
        n = np.cross(b - a, c - a)
        nlen = np.linalg.norm(n)
        n = n / nlen if nlen > 1e-12 else np.array([0.0, 1.0, 0.0])
        tri_idx = []
        for v in (a, b, c):
            # Weld vertices to ~0.25 mm tolerance to keep web mesh compact
            key = (round(float(v[0]) * 4000.0) / 4000.0, round(float(v[1]) * 4000.0) / 4000.0, round(float(v[2]) * 4000.0) / 4000.0)
            if key not in vert_map:
                idx = len(vertices)
                vert_map[key] = idx
                vertices.append([round(key[0], 4), round(key[1], 4), round(key[2], 4)])
                vert_normals.append(n.copy())
            else:
                idx = vert_map[key]
                vert_normals[idx] += n
            tri_idx.append(idx)
        if tri_idx[0] == tri_idx[1] or tri_idx[1] == tri_idx[2] or tri_idx[2] == tri_idx[0]:
            continue
        triangles.extend(tri_idx)
        for p_a, p_b in ((tri_idx[0], tri_idx[1]), (tri_idx[1], tri_idx[2]), (tri_idx[2], tri_idx[0])):
            ek = (p_a, p_b) if p_a < p_b else (p_b, p_a)
            if ek not in edge_set:
                edge_set.add(ek)
                edges.extend([ek[0], ek[1]])

    # Sample slightly INWARD (-vn) for internal-flow fluid domain
    offset_dist = 0.75 * max(LX / nx, LY / ny, LZ / nz)
    v_cp, v_p, v_spd = [], [], []
    for (vx, vy, vz), vn in zip(vertices, vert_normals):
        nlen = np.linalg.norm(vn)
        if nlen > 1e-9:
            vn = vn / nlen
        sx = vx - float(vn[0]) * offset_dist
        sy = vy - float(vn[1]) * offset_dist
        sz = vz - float(vn[2]) * offset_dist
        v_cp.append(round(trilinear_sample_3d(cp_fluid, sx, sy, sz), 3))
        v_p.append(round(trilinear_sample_3d(p_fluid, sx, sy, sz), 5))
        v_spd.append(round(trilinear_sample_3d(spd_fluid, sx, sy, sz) / u_in_lat, 3))

    # 2x downsampled mid-plane slice (128 x 124)
    z_mid = nz // 2
    slice_spd = (spd_arr[z_mid, ::2, ::2] / u_in_lat).ravel().tolist()
    slice_cp = cp_arr[z_mid, ::2, ::2].ravel().tolist()
    slice_solid = solid_arr[z_mid, ::2, ::2].ravel().tolist()
    s_ny, s_nx = spd_arr[z_mid, ::2, ::2].shape

    # Trace 24 streamlines seeded inside the Ø32 mm inlet bore
    dt = min(LX / nx, LY / ny, LZ / nz) * 0.65 / max(u_in_lat, 1e-4)
    streamlines = []
    for r_seed in [0.003, 0.008, 0.013]:
        for k in range(8):
            ang = 2.0 * math.pi * k / 8.0 + (0.2 if r_seed > 0.005 else 0.0)
            px, py, pz = 0.004, 0.062 + r_seed * math.cos(ang), 0.062 + r_seed * math.sin(ang)
            pts = [[round(px, 4), round(py, 4), round(pz, 4)]]
            vals = [round(trilinear_sample_3d(spd_arr, px, py, pz) / u_in_lat, 3)]
            for _ in range(280):
                u1 = trilinear_sample_3d(u_arr, px, py, pz)
                v1 = trilinear_sample_3d(v_arr, px, py, pz)
                w1 = trilinear_sample_3d(w_arr, px, py, pz)
                if (u1 * u1 + v1 * v1 + w1 * w1) < (1e-4 * u_in_lat) ** 2:
                    break
                px2, py2, pz2 = px + 0.5 * dt * u1, py + 0.5 * dt * v1, pz + 0.5 * dt * w1
                if not (0.001 <= px2 <= LX - 0.002 and 0.002 <= py2 <= LY - 0.002 and 0.002 <= pz2 <= LZ - 0.002):
                    break
                u2 = trilinear_sample_3d(u_arr, px2, py2, pz2)
                v2 = trilinear_sample_3d(v_arr, px2, py2, pz2)
                w2 = trilinear_sample_3d(w_arr, px2, py2, pz2)
                nx_p, ny_p, nz_p = px + dt * u2, py + dt * v2, pz + dt * w2
                if not (0.001 <= nx_p <= LX - 0.002 and 0.002 <= ny_p <= LY - 0.002 and 0.002 <= nz_p <= LZ - 0.002):
                    break
                ix = min(int(nx_p / LX * nx), nx - 1)
                iy = min(int(ny_p / LY * ny), ny - 1)
                iz = min(int(nz_p / LZ * nz), nz - 1)
                if solid_arr[iz, iy, ix] > 0:
                    break
                px, py, pz = nx_p, ny_p, nz_p
                pts.append([round(px, 4), round(py, 4), round(pz, 4)])
                vals.append(round(trilinear_sample_3d(spd_arr, px, py, pz) / u_in_lat, 3))
            if len(pts) >= 8:
                streamlines.append({"pts": pts, "val": vals})

    payload = {
        "case_id": meta["case_id"],
        "name": meta["case_name"],
        "is_compressible": False,
        "bounds": {"lx": LX, "ly": LY, "lz": LZ},
        "meta": {
            "grid": f"{nx}x{ny}x{nz}",
            "cd": round(meta["cd"], 4),
            "cl": round(meta["cl"], 4),
            "max_speed": round(meta["max_speed"], 4),
            "elapsed_ms": meta["elapsed_ms"],
            "backend": meta["backend"],
            "solid_cells": int(solid_arr.sum()),
            "surface_faces": len(surf["samples"]),
            "triangles": len(triangles) // 3,
        },
        "vertices": vertices,
        "triangles": triangles,
        "edges": edges,
        "fields": {"cp": v_cp, "pressure": v_p, "speed": v_spd},
        "slice": {
            "nx": s_nx,
            "ny": s_ny,
            "lx": LX,
            "ly": LY,
            "z": round((z_mid + 0.5) / nz * LZ, 4),
            "speed": [round(float(x), 3) for x in slice_spd],
            "cp": [round(float(x), 3) for x in slice_cp],
            "solid": slice_solid,
        },
        "streamlines": streamlines,
    }

    os.makedirs(os.path.dirname(out_json_path), exist_ok=True)
    with open(out_json_path, "w") as f:
        json.dump(payload, f, separators=(",", ":"))
    size_mb = os.path.getsize(out_json_path) / (1024 * 1024)
    print(f"Exported web mesh JSON: {out_json_path} ({size_mb:.2f} MB, verts={len(vertices)}, tris={len(triangles)//3}, lines={len(streamlines)})")


def main():
    baffled_dir = "output/3d_rocket_injector_baffled"
    unbaffled_dir = "output/3d_rocket_injector_unbaffled"

    baffled = analyze_case(baffled_dir, "Baffled Baseline")
    unbaffled = analyze_case(unbaffled_dir, "Unbaffled")

    for res in (baffled, unbaffled):
        print(f"=== {res['label']} ===")
        print(f"  m_in={res['m_in_kg_s']:.3f} kg/s, m_ports={res['m_ports_sum_kg_s']:.3f} kg/s, m_out={res['m_out_kg_s']:.3f} kg/s")
        print(f"  mass_err_in_out={res['mass_err_in_out_pct']:.2f}%, mass_err_in_ports={res['mass_err_in_ports_pct']:.2f}%")
        print(f"  dP={res['dp_bar']:.3f} bar ({res['dp_pa']/1000:.1f} kPa), Cd_eff={res['cd_eff']:.3f}")
        print(f"  RMS maldistribution={res['rms_maldistribution_pct']:.2f}%, max/min={res['max_min_port_ratio']:.2f}")
        for rname, rs in res["ring_stats"].items():
            print(f"    {rname}: {rs['norm_pct']:.1f}% ({rs['mean_kg_s']*1000:.2f} g/s per port)")

    fsi_b = export_fsi_loads(
        baffled_dir,
        baffled,
        extra_out_path="/Users/ajeet/Projects/CAD/liquid-rocket-injector-plate/exports/fsi_surface_loads_baffled.json",
    )
    fsi_u = export_fsi_loads(unbaffled_dir, unbaffled)
    print(f"FSI Baffled: {fsi_b['sample_count']} samples, axial force={fsi_b['integrated_axial_fluid_force_n']} N, O-ring annulus={fsi_b['oring_annulus_r60_to_r66_force_n']} N")
    print(f"FSI Unbaffled: {fsi_u['sample_count']} samples, axial force={fsi_u['integrated_axial_fluid_force_n']} N")

    plot_comparison(baffled, unbaffled, "output/injector_baffled_vs_unbaffled.png")
    print("Saved output/injector_baffled_vs_unbaffled.png and output/injector_baffled_vs_unbaffled_rings.png")
    export_web_mesh_json(
        baffled,
        "cad/injector_baffled_baseline_fluid.stl",
        "web/public/assets/data/cases3d/3d_rocket_injector_baffled_mesh.json",
    )


if __name__ == "__main__":
    main()
