#!/usr/bin/env python3
"""
Build ParaView-style 3D STL mesh + flow slice + RK4 streamline JSONs
and focused 300-DPI publication figures for all 3D hardware studies
and 2D/3D/Compressible benchmarks.
"""

import json
import os
import struct
import matplotlib
matplotlib.use("Agg")
import matplotlib.pyplot as plt
import numpy as np

WEB_DATA_DIR = "web/public/assets/data/cases3d"
WEB_IMG_3D_DIR = "web/public/assets/images/cases3d"
WEB_IMG_BENCH_DIR = "web/public/assets/images/benchmarks"


def read_binary_stl(path: str) -> np.ndarray:
    with open(path, "rb") as f:
        f.read(80)
        n_tris = struct.unpack("<I", f.read(4))[0]
        tris = np.empty((n_tris, 3, 3), dtype=np.float64)
        for i in range(n_tris):
            f.read(12)  # normal
            verts = struct.unpack("<9f", f.read(36))
            f.read(2)   # attr
            tris[i, 0] = verts[0:3]
            tris[i, 1] = verts[3:6]
            tris[i, 2] = verts[6:9]
    return tris


def subdivide_large_triangles(tris: np.ndarray, max_edge: float = 0.045, passes: int = 2) -> np.ndarray:
    cur = tris
    for _ in range(passes):
        out = []
        for t in cur:
            v0, v1, v2 = t[0], t[1], t[2]
            e01 = np.linalg.norm(v1 - v0)
            e12 = np.linalg.norm(v2 - v1)
            e20 = np.linalg.norm(v0 - v2)
            if max(e01, e12, e20) > max_edge:
                m01 = 0.5 * (v0 + v1)
                m12 = 0.5 * (v1 + v2)
                m20 = 0.5 * (v2 + v0)
                out.append([v0, m01, m20])
                out.append([m01, v1, m12])
                out.append([m20, m12, v2])
                out.append([m01, m12, m20])
            else:
                out.append([v0, v1, v2])
        cur = np.array(out, dtype=np.float64)
        if len(cur) > 30000:
            break
    return cur


def trilinear_sample_3d(field: np.ndarray, x: float, y: float, z: float, lx: float, ly: float, lz: float) -> float:
    nz, ny, nx = field.shape
    fx = np.clip(x / lx * nx - 0.5, 0.0, nx - 1.001)
    fy = np.clip(y / ly * ny - 0.5, 0.0, ny - 1.001)
    fz = np.clip(z / lz * nz - 0.5, 0.0, nz - 1.001)
    x0, y0, z0 = int(fx), int(fy), int(fz)
    tx, ty, tz = fx - x0, fy - y0, fz - z0
    x1, y1, z1 = min(x0 + 1, nx - 1), min(y0 + 1, ny - 1), min(z0 + 1, nz - 1)

    c00 = field[z0, y0, x0] * (1 - tx) + field[z0, y0, x1] * tx
    c10 = field[z0, y1, x0] * (1 - tx) + field[z0, y1, x1] * tx
    c01 = field[z1, y0, x0] * (1 - tx) + field[z1, y0, x1] * tx
    c11 = field[z1, y1, x0] * (1 - tx) + field[z1, y1, x1] * tx
    c0 = c00 * (1 - ty) + c10 * ty
    c1 = c01 * (1 - ty) + c11 * ty
    return float(c0 * (1 - tz) + c1 * tz)


def trace_streamlines_3d(
    u_arr, v_arr, w_arr, spd_arr, solid_arr, lx: float, ly: float, lz: float, u_ref: float, is_mach: bool
):
    nz, ny, nx = u_arr.shape
    # Seed rake upstream of the object across mid-span y and z
    ys = np.linspace(0.18 * ly, 0.82 * ly, 7)
    zs = np.linspace(0.24 * lz, 0.76 * lz, 5)
    x_start = 0.08 * lx
    dt = min(lx / nx, ly / ny, lz / nz) * 0.65 / max(u_ref, 1e-4)

    def vel_at(px, py, pz):
        return (
            trilinear_sample_3d(u_arr, px, py, pz, lx, ly, lz),
            trilinear_sample_3d(v_arr, px, py, pz, lx, ly, lz),
            trilinear_sample_3d(w_arr, px, py, pz, lx, ly, lz),
        )

    streamlines = []
    for z0 in zs:
        for y0 in ys:
            px, py, pz = x_start, float(y0), float(z0)
            pts = [[round(px, 4), round(py, 4), round(pz, 4)]]
            vals = [round(trilinear_sample_3d(spd_arr, px, py, pz, lx, ly, lz) / (1.0 if is_mach else u_ref), 3)]
            for _ in range(180):
                u1, v1, w1 = vel_at(px, py, pz)
                if (u1 * u1 + v1 * v1 + w1 * w1) < (1e-5 * u_ref) ** 2:
                    break
                px2, py2, pz2 = px + 0.5 * dt * u1, py + 0.5 * dt * v1, pz + 0.5 * dt * w1
                if not (0.01 * lx <= px2 <= 0.98 * lx and 0.01 * ly <= py2 <= 0.99 * ly and 0.01 * lz <= pz2 <= 0.99 * lz):
                    break
                u2, v2, w2 = vel_at(px2, py2, pz2)
                px3, py3, pz3 = px + 0.5 * dt * u2, py + 0.5 * dt * v2, pz + 0.5 * dt * w2
                u3, v3, w3 = vel_at(px3, py3, pz3)
                px4, py4, pz4 = px + dt * u3, py + dt * v3, pz + dt * w3
                u4, v4, w4 = vel_at(px4, py4, pz4)

                nx_p = px + (dt / 6.0) * (u1 + 2 * u2 + 2 * u3 + u4)
                ny_p = py + (dt / 6.0) * (v1 + 2 * v2 + 2 * v3 + v4)
                nz_p = pz + (dt / 6.0) * (w1 + 2 * w2 + 2 * w3 + w4)

                if not (0.01 * lx <= nx_p <= 0.97 * lx and 0.02 * ly <= ny_p <= 0.98 * ly and 0.02 * lz <= nz_p <= 0.98 * lz):
                    break
                ix = min(int(nx_p / lx * nx), nx - 1)
                iy = min(int(ny_p / ly * ny), ny - 1)
                iz = min(int(nz_p / lz * nz), nz - 1)
                if solid_arr[iz, iy, ix] > 0:
                    break
                px, py, pz = nx_p, ny_p, nz_p
                pts.append([round(px, 4), round(py, 4), round(pz, 4)])
                s_val = trilinear_sample_3d(spd_arr, px, py, pz, lx, ly, lz) / (1.0 if is_mach else u_ref)
                vals.append(round(s_val, 3))
            if len(pts) >= 6:
                streamlines.append({"pts": pts, "val": vals})
    return streamlines


def export_paraview_mesh_json(
    case_id: str, title: str, stl_path: str, lx: float, ly: float, lz: float, is_compressible: bool = False
):
    out_dir = os.path.join("output", case_id)
    with open(os.path.join(out_dir, "meta.json")) as f:
        meta = json.load(f)
    with open(os.path.join(out_dir, "snapshot_3d.json")) as f:
        snap = json.load(f)
    with open(os.path.join(out_dir, "surface_cp.json")) as f:
        surf = json.load(f)

    nx, ny, nz = snap["nx"], snap["ny"], snap["nz"]
    u_arr = np.array(snap["u"], dtype=np.float32).reshape((nz, ny, nx))
    v_arr = np.array(snap["v"], dtype=np.float32).reshape((nz, ny, nx))
    w_arr = np.array(snap["w"], dtype=np.float32).reshape((nz, ny, nx))
    p_arr = np.array(snap["pressure"], dtype=np.float32).reshape((nz, ny, nx))
    solid_arr = np.array(snap["solid"], dtype=np.uint8).reshape((nz, ny, nx))

    if is_compressible:
        with open(os.path.join(out_dir, "mach_3d.json")) as f:
            spd_arr = np.array(json.load(f), dtype=np.float32).reshape((nz, ny, nx))
        u_ref = float(meta.get("max_speed", 2.5)) / 1.15
        u_ref = 2.5
    else:
        spd_arr = np.array(snap["speed"], dtype=np.float32).reshape((nz, ny, nx))
        u_ref = 0.06

    p_inf = surf["p_inf"]
    q_inf = max(surf["q_inf"], 1e-8)
    cp_arr = (p_arr - p_inf) / q_inf

    # Replace solid interior pressure/cp with nearest fluid average for smooth interpolation
    fluid_mask = solid_arr == 0
    cp_fluid = cp_arr.copy()
    spd_fluid = spd_arr.copy()
    p_fluid = p_arr.copy()
    # Simple 1-pass neighbor dilation into solid boundary layer for clean surface sampling
    for _ in range(2):
        for dz, dy, dx in [(1,0,0),(-1,0,0),(0,1,0),(0,-1,0),(0,0,1),(0,0,-1)]:
            shifted_solid = np.roll(solid_arr, shift=(dz, dy, dx), axis=(0, 1, 2))
            fill_mask = (solid_arr > 0) & (shifted_solid == 0)
            cp_fluid[fill_mask] = np.roll(cp_fluid, shift=(dz, dy, dx), axis=(0, 1, 2))[fill_mask]
            spd_fluid[fill_mask] = np.roll(spd_fluid, shift=(dz, dy, dx), axis=(0, 1, 2))[fill_mask]
            p_fluid[fill_mask] = np.roll(p_fluid, shift=(dz, dy, dx), axis=(0, 1, 2))[fill_mask]

    tris = subdivide_large_triangles(read_binary_stl(stl_path), max_edge=0.045, passes=2)

    vert_map = {}
    vertices = []
    vert_normals = []
    triangles = []
    edge_set = set()
    edges = []

    for tri in tris:
        v0, v1, v2 = tri[0], tri[1], tri[2]
        n = np.cross(v1 - v0, v2 - v0)
        norm = np.linalg.norm(n)
        n = n / norm if norm > 1e-12 else np.array([0.0, 1.0, 0.0])

        tri_idx = []
        for v in (v0, v1, v2):
            key = (round(float(v[0]), 4), round(float(v[1]), 4), round(float(v[2]), 4))
            if key not in vert_map:
                idx = len(vertices)
                vert_map[key] = idx
                vertices.append([key[0], key[1], key[2]])
                vert_normals.append(n.copy())
            else:
                idx = vert_map[key]
                vert_normals[idx] += n
            tri_idx.append(idx)

        triangles.extend(tri_idx)
        for a, b in ((tri_idx[0], tri_idx[1]), (tri_idx[1], tri_idx[2]), (tri_idx[2], tri_idx[0])):
            ek = (a, b) if a < b else (b, a)
            if ek not in edge_set:
                edge_set.add(ek)
                edges.extend([ek[0], ek[1]])

    offset_dist = 0.75 * max(lx / nx, ly / ny, lz / nz)
    v_cp = []
    v_p = []
    v_spd = []
    for (vx, vy, vz), vn in zip(vertices, vert_normals):
        nlen = np.linalg.norm(vn)
        if nlen > 1e-9:
            vn = vn / nlen
        sx = vx + float(vn[0]) * offset_dist
        sy = vy + float(vn[1]) * offset_dist
        sz = vz + float(vn[2]) * offset_dist
        v_cp.append(round(trilinear_sample_3d(cp_fluid, sx, sy, sz, lx, ly, lz), 4))
        v_p.append(round(trilinear_sample_3d(p_fluid, sx, sy, sz, lx, ly, lz), 5))
        s_val = trilinear_sample_3d(spd_fluid, sx, sy, sz, lx, ly, lz) / (1.0 if is_compressible else u_ref)
        v_spd.append(round(s_val, 4))

    z_mid = nz // 2
    slice_spd = (spd_arr[z_mid] / (1.0 if is_compressible else u_ref)).ravel().tolist()
    slice_cp = cp_arr[z_mid].ravel().tolist()
    slice_solid = solid_arr[z_mid].ravel().tolist()

    streamlines = trace_streamlines_3d(
        u_arr, v_arr, w_arr, spd_arr, solid_arr, lx, ly, lz, u_ref, is_compressible
    )

    payload = {
        "case_id": case_id,
        "name": title,
        "is_compressible": is_compressible,
        "bounds": {"lx": lx, "ly": ly, "lz": lz},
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
        "fields": {
            "cp": v_cp,
            "pressure": v_p,
            "speed": v_spd,
        },
        "slice": {
            "nx": nx,
            "ny": ny,
            "lx": lx,
            "ly": ly,
            "z": round((z_mid + 0.5) / nz * lz, 4),
            "speed": [round(float(x), 3) for x in slice_spd],
            "cp": [round(float(x), 3) for x in slice_cp],
            "solid": slice_solid,
        },
        "streamlines": streamlines,
    }

    os.makedirs(WEB_DATA_DIR, exist_ok=True)
    out_path = os.path.join(WEB_DATA_DIR, f"{case_id}_mesh.json")
    with open(out_path, "w") as f:
        json.dump(payload, f, separators=(",", ":"))
    print(f"Exported ParaView mesh JSON: {out_path} (verts={len(vertices)}, tris={len(triangles)//3}, lines={len(streamlines)})")
    return meta, snap, surf, u_arr, v_arr, spd_arr, cp_arr, solid_arr


def plot_3d_case_figures(
    case_id: str, title: str, lx: float, ly: float, meta, u_arr, v_arr, spd_arr, cp_arr, solid_arr, is_compressible: bool
):
    os.makedirs(WEB_IMG_3D_DIR, exist_ok=True)
    nz, ny, nx = spd_arr.shape
    z_mid = nz // 2
    solid_slice = solid_arr[z_mid] > 0
    u_ref = 2.5 if is_compressible else 0.06
    extent = [0.0, lx, 0.0, ly]

    x_grid = np.linspace(0.0, lx, nx)
    y_grid = np.linspace(0.0, ly, ny)

    # 1. Velocity / Mach + Streamlines figure
    fig, ax = plt.subplots(figsize=(10.5, 4.4), dpi=300)
    vel_data = spd_arr[z_mid] if is_compressible else (spd_arr[z_mid] / u_ref)
    vel_masked = np.ma.masked_where(solid_slice, vel_data)
    cmap_name = "inferno" if is_compressible else "turbo"
    cmap_v = plt.get_cmap(cmap_name).copy()
    cmap_v.set_bad(color="#181a1f")

    im = ax.imshow(
        vel_masked, origin="lower", extent=extent, cmap=cmap_v,
        interpolation="bicubic", vmin=0.0,
        vmax=max(2.6 if is_compressible else 1.5, float(np.nanmax(vel_data))), aspect="auto"
    )
    ax.streamplot(
        x_grid, y_grid, u_arr[z_mid], v_arr[z_mid],
        color=(1, 1, 1, 0.55), density=1.5, linewidth=0.85, arrowsize=0.9
    )
    # Re-mask solid on top of streamlines
    solid_rgba = np.zeros((ny, nx, 4))
    solid_rgba[solid_slice] = [0.10, 0.11, 0.14, 1.0]
    ax.imshow(solid_rgba, origin="lower", extent=extent, aspect="auto", zorder=5)

    cb = fig.colorbar(im, ax=ax, fraction=0.032, pad=0.025)
    cb.set_label("Mach Number" if is_compressible else "Normalized Speed |V| / U_inf", fontsize=9.5)
    ax.set_title(f"{title} ({nx}x{ny}x{nz}): Mid-Plane Flow Field & Streamlines", fontsize=11.5, fontweight="bold")
    ax.set_xlabel("Streamwise x (m)")
    ax.set_ylabel("Vertical y (m)")
    plt.tight_layout()
    plt.savefig(os.path.join(WEB_IMG_3D_DIR, f"{case_id}_velocity.png"), dpi=300)
    plt.close(fig)

    # 2. Signed Cp figure
    fig, ax = plt.subplots(figsize=(10.5, 4.4), dpi=300)
    cp_slice = cp_arr[z_mid]
    cp_masked = np.ma.masked_where(solid_slice, cp_slice)
    cmap_cp = plt.get_cmap("RdBu_r").copy()
    cmap_cp.set_bad(color="#181a1f")
    cp_lim = float(np.percentile(np.abs(cp_slice[~solid_slice]), 98.5)) if np.any(~solid_slice) else 1.5
    cp_lim = max(cp_lim, 0.8)

    im = ax.imshow(
        cp_masked, origin="lower", extent=extent, cmap=cmap_cp,
        interpolation="bicubic", vmin=-cp_lim, vmax=cp_lim, aspect="auto"
    )
    ax.contour(x_grid, y_grid, cp_slice, levels=12, colors="#141413", linewidths=0.4, alpha=0.45)
    ax.imshow(solid_rgba, origin="lower", extent=extent, aspect="auto", zorder=5)
    cb = fig.colorbar(im, ax=ax, fraction=0.032, pad=0.025)
    cb.set_label("Pressure Coefficient Cp", fontsize=9.5)
    ax.set_title(f"{title}: Mid-Plane Pressure Coefficient Cp", fontsize=11.5, fontweight="bold")
    ax.set_xlabel("Streamwise x (m)")
    ax.set_ylabel("Vertical y (m)")
    plt.tight_layout()
    plt.savefig(os.path.join(WEB_IMG_3D_DIR, f"{case_id}_cp.png"), dpi=300)
    plt.close(fig)

    # 3. Quantitative curve
    fig, ax = plt.subplots(figsize=(9.5, 3.8), dpi=300)
    if is_compressible:
        p_inf = 1.0 / 1.4
        # Recover static pressure ratio from cp: p/p_inf = 1 + 0.5*gamma*M^2*Cp
        pr_line = 1.0 + 0.5 * 1.4 * (2.5 ** 2) * cp_arr[z_mid, ny // 2, :]
        ma_line = spd_arr[z_mid, ny // 2, :]
        ax.plot(x_grid, ma_line, label="Centerline Mach", color="#1b4965", lw=2.0)
        ax.plot(x_grid, pr_line, label="Static Pressure Ratio p / p_inf", color="#b83a2d", lw=1.8, ls="--")
        ax.set_xlabel("Axial x (m)")
        ax.set_ylabel("Mach / Pressure Ratio")
        ax.set_title(f"{title}: Centerline Shock & Expansion Profile", fontsize=11, fontweight="bold")
    else:
        for frac, col, ls in [(0.55, "#1b4965", "-"), (0.70, "#b83a2d", "--"), (0.85, "#1b7f5a", "-.")]:
            ix = int(frac * nx)
            ax.plot(u_arr[z_mid, :, ix] / u_ref, y_grid, label=f"x/L = {frac:.2f}", color=col, lw=1.9, ls=ls)
        ax.axvline(1.0, color="#6e6c66", lw=1.0, ls=":")
        ax.set_xlabel("Normalized Streamwise Velocity u / U_inf")
        ax.set_ylabel("Vertical y (m)")
        ax.set_title(f"{title}: Downstream Wake Velocity Profiles", fontsize=11, fontweight="bold")
    ax.grid(True, alpha=0.3)
    ax.legend(fontsize=9)
    plt.tight_layout()
    plt.savefig(os.path.join(WEB_IMG_3D_DIR, f"{case_id}_curve.png"), dpi=300)
    plt.close(fig)


def plot_2d_benchmarks():
    os.makedirs(WEB_IMG_BENCH_DIR, exist_ok=True)
    # 1. 2D Cavity Re=100 & Re=400 vs Ghia (1982)
    ghia_y = np.array([0.0000, 0.0547, 0.0625, 0.0703, 0.1016, 0.1719, 0.2813, 0.4531, 0.5000, 0.6172, 0.7344, 0.8516, 0.9531, 0.9609, 0.9688, 0.9766, 1.0000])
    ghia_u100 = np.array([0.0000, -0.0372, -0.0419, -0.0478, -0.0643, -0.1015, -0.1566, -0.2109, -0.2058, -0.1364, 0.0033, 0.2315, 0.6872, 0.7372, 0.7887, 0.8412, 1.0000])
    ghia_u400 = np.array([0.0000, -0.0819, -0.0927, -0.1034, -0.1461, -0.2430, -0.3273, -0.1712, -0.1148, 0.0214, 0.1626, 0.2909, 0.5589, 0.6176, 0.6844, 0.7584, 1.0000])

    with open("output/bench_2d_cavity_re100/snapshot.json") as f:
        s100 = json.load(f)
    with open("output/bench_2d_cavity_re400/snapshot.json") as f:
        s400 = json.load(f)

    fig, axes = plt.subplots(1, 3, figsize=(14.5, 4.3), dpi=300)
    for ax, snap, title in [(axes[0], s100, "Cavity Re=100 (128x128)"), (axes[1], s400, "Cavity Re=400 (128x128)")]:
        nx, ny = snap["nx"], snap["ny"]
        spd = np.array(snap["speed"]).reshape((ny, nx)) / 0.1
        u = np.array(snap["u"]).reshape((ny, nx))
        v = np.array(snap["v"]).reshape((ny, nx))
        im = ax.imshow(spd, origin="lower", extent=[0, 1, 0, 1], cmap="turbo", interpolation="bicubic", vmin=0, vmax=1.0)
        xg, yg = np.linspace(0, 1, nx), np.linspace(0, 1, ny)
        ax.streamplot(xg, yg, u, v, color=(1, 1, 1, 0.6), density=1.3, linewidth=0.8)
        ax.set_title(title, fontsize=10.5, fontweight="bold")
        ax.set_xlabel("x / L")
        ax.set_ylabel("y / L")
        fig.colorbar(im, ax=ax, fraction=0.046, pad=0.04)

    nx = s100["nx"]
    ny = s100["ny"]
    y_norm = np.linspace(0, 1, ny)
    u100_c = np.array(s100["u"]).reshape((ny, nx))[:, nx // 2] / 0.1
    u400_c = np.array(s400["u"]).reshape((ny, nx))[:, nx // 2] / 0.1
    axes[2].plot(u100_c, y_norm, color="#1b4965", lw=2.0, label="AK-Vortex Re=100")
    axes[2].scatter(ghia_u100, ghia_y, color="#1b4965", s=26, zorder=5, label="Ghia (1982) Re=100")
    axes[2].plot(u400_c, y_norm, color="#b83a2d", lw=2.0, ls="--", label="AK-Vortex Re=400")
    axes[2].scatter(ghia_u400, ghia_y, color="#b83a2d", marker="s", s=24, zorder=5, label="Ghia (1982) Re=400")
    axes[2].set_title("Centerline u(y) vs Ghia et al. (1982)", fontsize=10.5, fontweight="bold")
    axes[2].set_xlabel("u / U_lid")
    axes[2].set_ylabel("y / L")
    axes[2].grid(True, alpha=0.3)
    axes[2].legend(fontsize=8)
    plt.tight_layout()
    plt.savefig(os.path.join(WEB_IMG_BENCH_DIR, "2d_cavity_ghia.png"), dpi=300)
    plt.close(fig)

    # 2. 2D Cylinder Re=100
    with open("output/bench_2d_cylinder_re100/snapshot.json") as f:
        scyl = json.load(f)
    nx, ny = scyl["nx"], scyl["ny"]
    spd = np.array(scyl["speed"]).reshape((ny, nx)) / 0.1
    u = np.array(scyl["u"]).reshape((ny, nx))
    v = np.array(scyl["v"]).reshape((ny, nx))
    vor = np.array(scyl["vorticity"]).reshape((ny, nx))
    sol = np.array(scyl["solid"]).reshape((ny, nx)) > 0

    fig, axes = plt.subplots(2, 1, figsize=(11.0, 5.8), dpi=300)
    xg, yg = np.linspace(0, 2, nx), np.linspace(0, 1, ny)
    s_rgba = np.zeros((ny, nx, 4))
    s_rgba[sol] = [0.10, 0.11, 0.14, 1.0]
    im0 = axes[0].imshow(np.ma.masked_where(sol, spd), origin="lower", extent=[0, 2, 0, 1], cmap="turbo", interpolation="bicubic", vmin=0, vmax=1.45, aspect="auto")
    axes[0].streamplot(xg, yg, u, v, color=(1, 1, 1, 0.55), density=1.3, linewidth=0.8)
    axes[0].imshow(s_rgba, origin="lower", extent=[0, 2, 0, 1], aspect="auto", zorder=5)
    axes[0].set_title("2D Cylinder (Re=100): Velocity |V| / U_inf & Streamlines", fontsize=10.5, fontweight="bold")
    fig.colorbar(im0, ax=axes[0], fraction=0.025, pad=0.02)

    vlim = float(np.percentile(np.abs(vor[~sol]), 99))
    im1 = axes[1].imshow(np.ma.masked_where(sol, vor), origin="lower", extent=[0, 2, 0, 1], cmap="RdBu_r", interpolation="bicubic", vmin=-vlim, vmax=vlim, aspect="auto")
    axes[1].imshow(s_rgba, origin="lower", extent=[0, 2, 0, 1], aspect="auto", zorder=5)
    axes[1].set_title("2D Cylinder (Re=100): Von Karman Vortex Street Vorticity", fontsize=10.5, fontweight="bold")
    axes[1].set_xlabel("x (m)")
    fig.colorbar(im1, ax=axes[1], fraction=0.025, pad=0.02)
    plt.tight_layout()
    plt.savefig(os.path.join(WEB_IMG_BENCH_DIR, "2d_cylinder_re100.png"), dpi=300)
    plt.close(fig)

    # 3. 2D Step & Orifice Plate
    for out_name, img_name, title, lx, ly in [
        ("bench_2d_step_re100", "2d_step_armaly.png", "2D Backward-Facing Step (Re=100, Armaly Benchmark)", 4.0, 1.0),
        ("bench_2d_orifice_1p1h", "2d_orifice_1p1h.png", "2D Orifice Plate 1p1h (Re=100, ISO 5167 Loss)", 4.0, 1.0),
    ]:
        with open(f"output/{out_name}/snapshot.json") as f:
            sn = json.load(f)
        nx, ny = sn["nx"], sn["ny"]
        u_in = 0.025 if "orifice" in out_name else 0.1
        spd = np.array(sn["speed"]).reshape((ny, nx)) / u_in
        u = np.array(sn["u"]).reshape((ny, nx))
        v = np.array(sn["v"]).reshape((ny, nx))
        p = np.array(sn["pressure"]).reshape((ny, nx))
        sol = np.array(sn["solid"]).reshape((ny, nx)) > 0
        s_rgba = np.zeros((ny, nx, 4))
        s_rgba[sol] = [0.10, 0.11, 0.14, 1.0]
        xg, yg = np.linspace(0, lx, nx), np.linspace(0, ly, ny)

        fig, axes = plt.subplots(2, 1, figsize=(11.0, 5.2), dpi=300)
        im0 = axes[0].imshow(np.ma.masked_where(sol, spd), origin="lower", extent=[0, lx, 0, ly], cmap="turbo", interpolation="bicubic", aspect="auto")
        axes[0].streamplot(xg, yg, u, v, color=(1, 1, 1, 0.55), density=1.2, linewidth=0.8)
        axes[0].imshow(s_rgba, origin="lower", extent=[0, lx, 0, ly], aspect="auto", zorder=5)
        axes[0].set_title(f"{title}: Velocity |V|/U_inf", fontsize=10.5, fontweight="bold")
        fig.colorbar(im0, ax=axes[0], fraction=0.025, pad=0.02)

        axes[1].plot(xg, p[ny // 2, :], color="#1b4965", lw=2.0)
        axes[1].set_title("Centerline Static Pressure Distribution", fontsize=10.5, fontweight="bold")
        axes[1].set_xlabel("x (m)")
        axes[1].set_ylabel("p (lattice)")
        axes[1].grid(True, alpha=0.3)
        plt.tight_layout()
        plt.savefig(os.path.join(WEB_IMG_BENCH_DIR, img_name), dpi=300)
        plt.close(fig)


def plot_sod_and_bow_shock():
    os.makedirs(WEB_IMG_BENCH_DIR, exist_ok=True)
    with open("output/bench_sod_tube/sod_profile.json") as f:
        sod = json.load(f)
    x = np.array(sod["x"])
    rho = np.array(sod["rho"])
    u = np.array(sod["u"])
    p = np.array(sod["p"])

    # Exact Riemann solution at t = 0.20 for Sod problem
    t = 0.20
    gamma = 1.4
    x0 = 0.5
    p_star = 0.30313
    u_star = 0.92745
    rho_l, p_l, a_l = 1.0, 1.0, np.sqrt(1.4)
    rho_r, p_r, a_r = 0.125, 0.1, np.sqrt(1.4 * 0.1 / 0.125)
    rho_star_l = rho_l * (p_star / p_l) ** (1.0 / gamma)
    rho_star_r = rho_r * ((p_star / p_r + (gamma - 1) / (gamma + 1)) / ((gamma - 1) / (gamma + 1) * (p_star / p_r) + 1))
    s_shock = a_r * np.sqrt((gamma + 1) / (2 * gamma) * (p_star / p_r) + (gamma - 1) / (2 * gamma))
    a_star_l = a_l * (p_star / p_l) ** ((gamma - 1) / (2 * gamma))
    x_head = x0 - a_l * t
    x_tail = x0 + (u_star - a_star_l) * t
    x_contact = x0 + u_star * t
    x_shock = x0 + s_shock * t

    rho_ex, u_ex, p_ex = np.zeros_like(x), np.zeros_like(x), np.zeros_like(x)
    for i, xi in enumerate(x):
        if xi < x_head:
            rho_ex[i], u_ex[i], p_ex[i] = rho_l, 0.0, p_l
        elif xi < x_tail:
            u_fan = 2.0 / (gamma + 1) * (a_l + (xi - x0) / t)
            a_fan = 2.0 / (gamma + 1) * (a_l - (gamma - 1) / 2.0 * (xi - x0) / t)
            rho_ex[i] = rho_l * (a_fan / a_l) ** (2.0 / (gamma - 1))
            p_ex[i] = p_l * (a_fan / a_l) ** (2.0 * gamma / (gamma - 1))
            u_ex[i] = u_fan
        elif xi < x_contact:
            rho_ex[i], u_ex[i], p_ex[i] = rho_star_l, u_star, p_star
        elif xi < x_shock:
            rho_ex[i], u_ex[i], p_ex[i] = rho_star_r, u_star, p_star
        else:
            rho_ex[i], u_ex[i], p_ex[i] = rho_r, 0.0, p_r

    fig, axes = plt.subplots(1, 3, figsize=(14.5, 4.0), dpi=300)
    for ax, num, ex, label in [
        (axes[0], rho, rho_ex, "Density rho"),
        (axes[1], p, p_ex, "Pressure p"),
        (axes[2], u, u_ex, "Velocity u"),
    ]:
        ax.plot(x, ex, color="#141413", lw=1.8, label="Exact Riemann")
        ax.plot(x, num, color="#b83a2d", lw=1.8, ls="--", label="AK-Vortex HLLC/MUSCL")
        ax.set_xlabel("x (m)")
        ax.set_ylabel(label)
        ax.set_title(label, fontsize=10.5, fontweight="bold")
        ax.grid(True, alpha=0.3)
        ax.legend(fontsize=8)
    fig.suptitle("Sod Shock Tube (t = 0.20, 128 Cells): Exact Riemann Verification", fontsize=12, fontweight="bold")
    plt.tight_layout(rect=[0, 0, 1, 0.94])
    plt.savefig(os.path.join(WEB_IMG_BENCH_DIR, "3d_sod_shock_tube.png"), dpi=300)
    plt.close(fig)

    # 3D Sphere Bow Shock Ma=2.0
    with open("output/bench_3d_sphere_m20/snapshot_3d.json") as f:
        sn = json.load(f)
    with open("output/bench_3d_sphere_m20/mach_3d.json") as f:
        ma = np.array(json.load(f), dtype=np.float32).reshape((sn["nz"], sn["ny"], sn["nx"]))
    nx, ny, nz = sn["nx"], sn["ny"], sn["nz"]
    p = np.array(sn["pressure"], dtype=np.float32).reshape((nz, ny, nx))
    sol = np.array(sn["solid"], dtype=np.uint8).reshape((nz, ny, nx))
    zm = nz // 2
    p_inf = 1.0 / 1.4
    s_rgba = np.zeros((ny, nx, 4))
    s_rgba[sol[zm] > 0] = [0.10, 0.11, 0.14, 1.0]

    fig, axes = plt.subplots(1, 2, figsize=(12.5, 4.3), dpi=300)
    im0 = axes[0].imshow(np.ma.masked_where(sol[zm] > 0, ma[zm]), origin="lower", extent=[0, 2, 0, 1], cmap="inferno", interpolation="bicubic", vmin=0, vmax=2.2, aspect="auto")
    axes[0].imshow(s_rgba, origin="lower", extent=[0, 2, 0, 1], aspect="auto", zorder=5)
    axes[0].set_title("3D Sphere (Ma=2.0): Mach Number", fontsize=10.5, fontweight="bold")
    axes[0].set_xlabel("x (m)")
    axes[0].set_ylabel("y (m)")
    fig.colorbar(im0, ax=axes[0], fraction=0.04, pad=0.03)

    im1 = axes[1].imshow(np.ma.masked_where(sol[zm] > 0, p[zm] / p_inf), origin="lower", extent=[0, 2, 0, 1], cmap="RdBu_r", interpolation="bicubic", vmin=0.5, vmax=5.5, aspect="auto")
    axes[1].imshow(s_rgba, origin="lower", extent=[0, 2, 0, 1], aspect="auto", zorder=5)
    axes[1].set_title("3D Sphere (Ma=2.0): Bow Shock Pressure Ratio p / p_inf", fontsize=10.5, fontweight="bold")
    axes[1].set_xlabel("x (m)")
    fig.colorbar(im1, ax=axes[1], fraction=0.04, pad=0.03)
    plt.tight_layout()
    plt.savefig(os.path.join(WEB_IMG_BENCH_DIR, "3d_sphere_bow_shock.png"), dpi=300)
    plt.close(fig)


def plot_drs_comparison():
    with open("output/3d_rear_wing_drs_closed/meta.json") as f:
        mc = json.load(f)
    with open("output/3d_rear_wing_drs_open/meta.json") as f:
        mo = json.load(f)
    fig, axes = plt.subplots(1, 2, figsize=(10.5, 4.0), dpi=300)
    labels = ["DRS Closed (28 deg)", "DRS Open (4 deg)"]
    cds = [mc["cd"], mo["cd"]]
    dfs = [-mc["cl"], -mo["cl"]]
    x = np.arange(2)
    w = 0.34
    b1 = axes[0].bar(x - w / 2, dfs, width=w, label="Downforce (-Cl)", color="#1b4965")
    b2 = axes[0].bar(x + w / 2, cds, width=w, label="Drag (Cd)", color="#b83a2d")
    axes[0].set_xticks(x)
    axes[0].set_xticklabels(labels)
    axes[0].set_ylabel("Force Coefficient")
    axes[0].set_title("Force Coefficient Comparison", fontsize=10.5, fontweight="bold")
    axes[0].grid(axis="y", alpha=0.3)
    axes[0].legend(fontsize=9)
    for b in list(b1) + list(b2):
        axes[0].text(b.get_x() + b.get_width() / 2, b.get_height() + 0.03, f"{b.get_height():.3f}", ha="center", fontsize=8.5)

    eff = [d / max(c, 1e-6) for d, c in zip(dfs, cds)]
    b3 = axes[1].bar(labels, eff, width=0.45, color=["#1b7f5a", "#6e6c66"])
    axes[1].set_ylabel("Efficiency (-Cl / Cd)")
    axes[1].set_title("Aerodynamic Efficiency", fontsize=10.5, fontweight="bold")
    axes[1].grid(axis="y", alpha=0.3)
    for b in b3:
        axes[1].text(b.get_x() + b.get_width() / 2, b.get_height() + 0.03, f"{b.get_height():.3f}", ha="center", fontsize=8.5)
    plt.tight_layout()
    plt.savefig(os.path.join(WEB_IMG_3D_DIR, "rear_wing_drs_comparison.png"), dpi=300)
    plt.close(fig)


if __name__ == "__main__":
    cases_3d = [
        ("3d_uav_wing_winglet", "3D Swept UAV Wing with Winglet", "cad/uav_wing_winglet.stl", 2.5, 1.0, 1.2, False),
        ("3d_rear_wing_drs_closed", "3D Motorsport Rear Wing (DRS Closed)", "cad/rear_wing_drs_closed.stl", 2.5, 1.0, 1.0, False),
        ("3d_rear_wing_drs_open", "3D Motorsport Rear Wing (DRS Open)", "cad/rear_wing_drs_open.stl", 2.5, 1.0, 1.0, False),
        ("3d_ducted_fan_shroud", "3D Ducted Fan Shroud & Stators", "cad/ducted_fan_shroud.stl", 2.4, 1.0, 1.0, False),
        ("3d_finned_actuator", "3D Finned Robotics Actuator Housing", "cad/finned_actuator_housing.stl", 2.4, 1.0, 1.0, False),
        ("3d_titanium_grid_fin_m25", "3D Supersonic Titanium Grid Fin (Ma=2.5)", "cad/titanium_grid_fin.stl", 2.4, 1.0, 1.0, True),
        ("bench_3d_sphere_stl_re100", "3D Sphere STL Benchmark (Re=100)", "cad/sphere_d025.stl", 2.0, 1.0, 1.0, False),
        ("bench_3d_ahmed_25deg", "3D Ahmed Body 25 deg Slant (STL)", "cad/ahmed_body_25deg.stl", 2.5, 1.0, 1.0, False),
    ]
    summary = {}
    for cid, title, stl, lx, ly, lz, is_comp in cases_3d:
        meta, snap, surf, u, v, spd, cp, sol = export_paraview_mesh_json(cid, title, stl, lx, ly, lz, is_comp)
        plot_3d_case_figures(cid, title, lx, ly, meta, u, v, spd, cp, sol, is_comp)
        summary[cid] = {
            "grid": f"{snap['nx']}x{snap['ny']}x{snap['nz']}",
            "cd": round(meta["cd"], 4),
            "cl": round(meta["cl"], 4),
            "max_speed": round(meta["max_speed"], 4),
            "elapsed_ms": meta["elapsed_ms"],
            "solid_cells": int(sol.sum()),
            "surface_faces": len(surf["samples"]),
            "backend": meta["backend"],
        }

    # Copy bench_3d_sphere_stl_re100 and bench_3d_ahmed_25deg velocity plots into benchmarks/ too
    import shutil
    os.makedirs(WEB_IMG_BENCH_DIR, exist_ok=True)
    shutil.copyfile(os.path.join(WEB_IMG_3D_DIR, "bench_3d_sphere_stl_re100_velocity.png"), os.path.join(WEB_IMG_BENCH_DIR, "3d_sphere_re100.png"))
    shutil.copyfile(os.path.join(WEB_IMG_3D_DIR, "bench_3d_ahmed_25deg_velocity.png"), os.path.join(WEB_IMG_BENCH_DIR, "3d_ahmed_25deg.png"))

    plot_drs_comparison()
    plot_2d_benchmarks()
    plot_sod_and_bow_shock()

    # 3D Cavity benchmark plot
    with open("output/bench_3d_cavity_re100/snapshot_3d.json") as f:
        sc = json.load(f)
    nx, ny, nz = sc["nx"], sc["ny"], sc["nz"]
    zm = nz // 2
    spd = np.array(sc["speed"]).reshape((nz, ny, nx))[zm] / 0.08
    u = np.array(sc["u"]).reshape((nz, ny, nx))[zm]
    v = np.array(sc["v"]).reshape((nz, ny, nx))[zm]
    fig, axes = plt.subplots(1, 2, figsize=(11.0, 4.3), dpi=300)
    im = axes[0].imshow(spd, origin="lower", extent=[0, 1, 0, 1], cmap="turbo", interpolation="bicubic", vmin=0, vmax=1.0)
    axes[0].streamplot(np.linspace(0, 1, nx), np.linspace(0, 1, ny), u, v, color=(1, 1, 1, 0.6), density=1.3, linewidth=0.8)
    axes[0].set_title("3D Cubic Cavity (Re=100, 48x48x48): Mid-Plane z=0.5", fontsize=10.5, fontweight="bold")
    fig.colorbar(im, ax=axes[0], fraction=0.046, pad=0.04)
    axes[1].plot(u[:, nx // 2] / 0.08, np.linspace(0, 1, ny), color="#1b4965", lw=2.0, label="Mid-plane u(y) / U_lid")
    axes[1].axvline(0.0, color="#6e6c66", lw=0.9, ls=":")
    axes[1].set_xlabel("u / U_lid")
    axes[1].set_ylabel("y / L")
    axes[1].set_title("3D Cavity Vertical Centerline Profile", fontsize=10.5, fontweight="bold")
    axes[1].grid(True, alpha=0.3)
    axes[1].legend(fontsize=9)
    plt.tight_layout()
    plt.savefig(os.path.join(WEB_IMG_BENCH_DIR, "3d_cavity_re100.png"), dpi=300)
    plt.close(fig)

    with open("web/public/assets/data/metrics_summary.json", "w") as f:
        json.dump(summary, f, indent=2)
    print("ALL PUBLICATION ASSETS GENERATED SUCCESSFULLY.")
