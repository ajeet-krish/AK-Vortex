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


if __name__ == "__main__":
    main()
