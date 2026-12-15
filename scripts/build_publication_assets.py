#!/usr/bin/env python3
"""
Build ParaView-style 3D STL mesh + flow slice + bidirectional wake-seeded RK4
streamline JSONs, plus exact STL-sliced 64-level 300-DPI publication figures.
"""

import json
import os
import shutil
import struct
import matplotlib
matplotlib.use("Agg")
import matplotlib.pyplot as plt
from matplotlib.patches import Polygon as MplPolygon
import numpy as np

WEB_DATA_DIR = "web/public/assets/data/cases3d"
WEB_IMG_3D_DIR = "web/public/assets/images/cases3d"
WEB_IMG_BENCH_DIR = "web/public/assets/images/benchmarks"


def read_snapshot_3d(out_dir: str):
    bin_path = os.path.join(out_dir, "snapshot_3d.bin")
    if os.path.exists(bin_path):
        with open(bin_path, "rb") as f:
            magic = f.read(4)
            assert magic == b"V3D1", f"Invalid V3D1 magic in {bin_path}"
            nx, ny, nz = struct.unpack("<3I", f.read(12))
            step = struct.unpack("<Q", f.read(8))[0]
            n = nx * ny * nz
            u = np.fromfile(f, dtype="<f4", count=n).reshape((nz, ny, nx))
            v = np.fromfile(f, dtype="<f4", count=n).reshape((nz, ny, nx))
            w = np.fromfile(f, dtype="<f4", count=n).reshape((nz, ny, nx))
            spd = np.fromfile(f, dtype="<f4", count=n).reshape((nz, ny, nx))
            rho = np.fromfile(f, dtype="<f4", count=n).reshape((nz, ny, nx))
            p = np.fromfile(f, dtype="<f4", count=n).reshape((nz, ny, nx))
            sol = np.fromfile(f, dtype=np.uint8, count=n).reshape((nz, ny, nx))
        return {"nx": nx, "ny": ny, "nz": nz, "step": step}, u, v, w, spd, rho, p, sol

    with open(os.path.join(out_dir, "snapshot_3d.json")) as f:
        sn = json.load(f)
    nx, ny, nz = sn["nx"], sn["ny"], sn["nz"]
    return (
        sn,
        np.array(sn["u"], dtype=np.float32).reshape((nz, ny, nx)),
        np.array(sn["v"], dtype=np.float32).reshape((nz, ny, nx)),
        np.array(sn["w"], dtype=np.float32).reshape((nz, ny, nx)),
        np.array(sn["speed"], dtype=np.float32).reshape((nz, ny, nx)),
        np.array(sn["rho"], dtype=np.float32).reshape((nz, ny, nx)),
        np.array(sn["pressure"], dtype=np.float32).reshape((nz, ny, nx)),
        np.array(sn["solid"], dtype=np.uint8).reshape((nz, ny, nx)),
    )


def read_mach_3d(out_dir: str, shape):
    bin_path = os.path.join(out_dir, "mach_3d.bin")
    if os.path.exists(bin_path):
        return np.fromfile(bin_path, dtype="<f4").reshape(shape)
    with open(os.path.join(out_dir, "mach_3d.json")) as f:
        return np.array(json.load(f), dtype=np.float32).reshape(shape)


def read_binary_stl(path: str) -> np.ndarray:
    with open(path, "rb") as f:
        f.read(80)
        n_tris = struct.unpack("<I", f.read(4))[0]
        tris = np.empty((n_tris, 3, 3), dtype=np.float64)
        for i in range(n_tris):
            f.read(12)
            verts = struct.unpack("<9f", f.read(36))
            f.read(2)
            tris[i, 0] = verts[0:3]
            tris[i, 1] = verts[3:6]
            tris[i, 2] = verts[6:9]
    return tris


def slice_stl_polygons(tris: np.ndarray, z_plane: float):
    """Intersect 3D STL triangles with z = z_plane and chain segments into closed 2D loops."""
    segs = []
    for tri in tris:
        z_vals = tri[:, 2] - z_plane
        # Nudge exact plane vertices slightly to avoid degenerate edge cases
        z_vals = np.where(np.abs(z_vals) < 1e-9, 1e-9, z_vals)
        above = z_vals > 0
        if np.all(above) or not np.any(above):
            continue
        pts = []
        for a, b in ((0, 1), (1, 2), (2, 0)):
            if above[a] != above[b]:
                t = z_vals[a] / (z_vals[a] - z_vals[b])
                p = tri[a, :2] + t * (tri[b, :2] - tri[a, :2])
                pts.append((float(p[0]), float(p[1])))
        if len(pts) == 2:
            if (pts[0][0] - pts[1][0]) ** 2 + (pts[0][1] - pts[1][1]) ** 2 > 1e-12:
                segs.append((pts[0], pts[1]))

    if not segs:
        return []

    def qkey(pt):
        return (round(pt[0], 5), round(pt[1], 5))

    adj = {}
    for idx, (p0, p1) in enumerate(segs):
        k0, k1 = qkey(p0), qkey(p1)
        adj.setdefault(k0, []).append((idx, p1, k1))
        adj.setdefault(k1, []).append((idx, p0, k0))

    used = [False] * len(segs)
    loops = []
    for i, (p0, p1) in enumerate(segs):
        if used[i]:
            continue
        used[i] = True
        loop = [p0, p1]
        cur_k = qkey(p1)
        start_k = qkey(p0)
        for _ in range(len(segs)):
            if cur_k == start_k:
                break
            nxt = None
            for seg_i, pt_other, k_other in adj.get(cur_k, []):
                if not used[seg_i]:
                    used[seg_i] = True
                    nxt = (pt_other, k_other)
                    break
            if nxt is None:
                break
            loop.append(nxt[0])
            cur_k = nxt[1]
        if len(loop) >= 3:
            loops.append(np.array(loop, dtype=np.float64))
    return loops


def subdivide_large_triangles(tris: np.ndarray, max_edge: float = 0.045, passes: int = 2) -> np.ndarray:
    cur = tris
    for _ in range(passes):
        out = []
        for t in cur:
            v0, v1, v2 = t[0], t[1], t[2]
            if max(np.linalg.norm(v1 - v0), np.linalg.norm(v2 - v1), np.linalg.norm(v0 - v2)) > max_edge:
                m01, m12, m20 = 0.5 * (v0 + v1), 0.5 * (v1 + v2), 0.5 * (v2 + v0)
                out.extend([[v0, m01, m20], [m01, v1, m12], [m20, m12, v2], [m01, m12, m20]])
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
    return float((c00 * (1 - ty) + c10 * ty) * (1 - tz) + (c01 * (1 - ty) + c11 * ty) * tz)


def trace_streamlines_3d(
    u_arr, v_arr, w_arr, spd_arr, solid_arr, tris, lx: float, ly: float, lz: float, u_ref: float, is_mach: bool
):
    nz, ny, nx = u_arr.shape
    dt = min(lx / nx, ly / ny, lz / nz) * 0.65 / max(u_ref, 1e-4)

    def vel_at(px, py, pz):
        return (
            trilinear_sample_3d(u_arr, px, py, pz, lx, ly, lz),
            trilinear_sample_3d(v_arr, px, py, pz, lx, ly, lz),
            trilinear_sample_3d(w_arr, px, py, pz, lx, ly, lz),
        )

    def integrate(px0, py0, pz0, sign: float, max_steps: int):
        px, py, pz = float(px0), float(py0), float(pz0)
        pts = [[round(px, 4), round(py, 4), round(pz, 4)]]
        vals = [round(trilinear_sample_3d(spd_arr, px, py, pz, lx, ly, lz) / (1.0 if is_mach else u_ref), 3)]
        h = dt * sign
        for _ in range(max_steps):
            u1, v1, w1 = vel_at(px, py, pz)
            if (u1 * u1 + v1 * v1 + w1 * w1) < (1e-5 * u_ref) ** 2:
                break
            px2, py2, pz2 = px + 0.5 * h * u1, py + 0.5 * h * v1, pz + 0.5 * h * w1
            if not (0.01 * lx <= px2 <= 0.98 * lx and 0.01 * ly <= py2 <= 0.99 * ly and 0.01 * lz <= pz2 <= 0.99 * lz):
                break
            u2, v2, w2 = vel_at(px2, py2, pz2)
            px3, py3, pz3 = px + 0.5 * h * u2, py + 0.5 * h * v2, pz + 0.5 * h * w2
            u3, v3, w3 = vel_at(px3, py3, pz3)
            px4, py4, pz4 = px + h * u3, py + h * v3, pz + h * w3
            u4, v4, w4 = vel_at(px4, py4, pz4)
            nx_p = px + (h / 6.0) * (u1 + 2 * u2 + 2 * u3 + u4)
            ny_p = py + (h / 6.0) * (v1 + 2 * v2 + 2 * v3 + v4)
            nz_p = pz + (h / 6.0) * (w1 + 2 * w2 + 2 * w3 + w4)
            if not (0.01 * lx <= nx_p <= 0.97 * lx and 0.02 * ly <= ny_p <= 0.98 * ly and 0.02 * lz <= nz_p <= 0.98 * lz):
                break
            ix = min(int(nx_p / lx * nx), nx - 1)
            iy = min(int(ny_p / ly * ny), ny - 1)
            iz = min(int(nz_p / lz * nz), nz - 1)
            if solid_arr[iz, iy, ix] > 0:
                break
            px, py, pz = nx_p, ny_p, nz_p
            pts.append([round(px, 4), round(py, 4), round(pz, 4)])
            vals.append(round(trilinear_sample_3d(spd_arr, px, py, pz, lx, ly, lz) / (1.0 if is_mach else u_ref), 3))
        return pts, vals

    streamlines = []
    # 1. Upstream freestream rake
    for z0 in np.linspace(0.24 * lz, 0.76 * lz, 5):
        for y0 in np.linspace(0.18 * ly, 0.82 * ly, 7):
            pts, vals = integrate(0.08 * lx, y0, z0, 1.0, 200)
            if len(pts) >= 6:
                streamlines.append({"pts": pts, "val": vals})

    # 2. Bidirectional wake recirculation seeds behind the CAD bounding box
    flat = tris.reshape(-1, 3)
    x_max = float(flat[:, 0].max())
    y_min, y_max = float(flat[:, 1].min()), float(flat[:, 1].max())
    z_min, z_max = float(flat[:, 2].min()), float(flat[:, 2].max())
    yc = 0.5 * (y_min + y_max)
    zc = 0.5 * (z_min + z_max)
    yh = max(0.35 * (y_max - y_min), 0.06)
    zh = max(0.30 * (z_max - z_min), 0.06)

    for wx in np.linspace(min(x_max + 0.03, 0.85 * lx), min(x_max + 0.35, 0.90 * lx), 4):
        for wy in np.linspace(max(0.05 * ly, yc - yh), min(0.95 * ly, yc + yh), 3):
            for wz in np.linspace(max(0.08 * lz, zc - zh), min(0.92 * lz, zc + zh), 2):
                ix = min(int(wx / lx * nx), nx - 1)
                iy = min(int(wy / ly * ny), ny - 1)
                iz = min(int(wz / lz * nz), nz - 1)
                if solid_arr[iz, iy, ix] > 0:
                    continue
                b_pts, b_vals = integrate(wx, wy, wz, -1.0, 90)
                f_pts, f_vals = integrate(wx, wy, wz, 1.0, 110)
                full_pts = list(reversed(b_pts)) + f_pts[1:]
                full_vals = list(reversed(b_vals)) + f_vals[1:]
                if len(full_pts) >= 8:
                    streamlines.append({"pts": full_pts, "val": full_vals})

    return streamlines


def export_paraview_mesh_json(
    case_id: str, title: str, stl_path: str, lx: float, ly: float, lz: float, is_compressible: bool = False
):
    out_dir = os.path.join("output", case_id)
    with open(os.path.join(out_dir, "meta.json")) as f:
        meta = json.load(f)
    snap, u_arr, v_arr, w_arr, spd_arr, _rho, p_arr, solid_arr = read_snapshot_3d(out_dir)
    with open(os.path.join(out_dir, "surface_cp.json")) as f:
        surf = json.load(f)

    nx, ny, nz = snap["nx"], snap["ny"], snap["nz"]
    if is_compressible:
        spd_arr = read_mach_3d(out_dir, (nz, ny, nx))
        u_ref = 2.5
    else:
        u_ref = 0.06

    p_inf = surf["p_inf"]
    q_inf = max(surf["q_inf"], 1e-8)
    cp_arr = (p_arr - p_inf) / q_inf

    cp_fluid = cp_arr.copy()
    spd_fluid = spd_arr.copy()
    p_fluid = p_arr.copy()
    for _ in range(2):
        for dz, dy, dx in [(1,0,0),(-1,0,0),(0,1,0),(0,-1,0),(0,0,1),(0,0,-1)]:
            shifted_solid = np.roll(solid_arr, shift=(dz, dy, dx), axis=(0, 1, 2))
            fill_mask = (solid_arr > 0) & (shifted_solid == 0)
            cp_fluid[fill_mask] = np.roll(cp_fluid, shift=(dz, dy, dx), axis=(0, 1, 2))[fill_mask]
            spd_fluid[fill_mask] = np.roll(spd_fluid, shift=(dz, dy, dx), axis=(0, 1, 2))[fill_mask]
            p_fluid[fill_mask] = np.roll(p_fluid, shift=(dz, dy, dx), axis=(0, 1, 2))[fill_mask]

    raw_tris = read_binary_stl(stl_path)
    tris = subdivide_large_triangles(raw_tris, max_edge=0.045, passes=1)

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
    v_cp, v_p, v_spd = [], [], []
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
        u_arr, v_arr, w_arr, spd_arr, solid_arr, raw_tris, lx, ly, lz, u_ref, is_compressible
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
        "fields": {"cp": v_cp, "pressure": v_p, "speed": v_spd},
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
    return meta, snap, surf, raw_tris, u_arr, v_arr, spd_arr, cp_arr, solid_arr


def draw_cad_polygons(ax, loops):
    for loop in loops:
        poly = MplPolygon(loop, closed=True, facecolor="#181a1f", edgecolor="#ffffff", linewidth=1.1, zorder=6)
        ax.add_patch(poly)


def plot_3d_case_figures(
    case_id: str, title: str, lx: float, ly: float, lz: float, meta, raw_tris, u_arr, v_arr, spd_arr, cp_arr, solid_arr, is_compressible: bool
):
    os.makedirs(WEB_IMG_3D_DIR, exist_ok=True)
    nz, ny, nx = spd_arr.shape
    z_mid = nz // 2
    z_phys = (z_mid + 0.5) / nz * lz
    cad_loops = slice_stl_polygons(raw_tris, z_phys)
    u_ref = 2.5 if is_compressible else 0.06
    x_grid = np.linspace(0.0, lx, nx)
    y_grid = np.linspace(0.0, ly, ny)
    X, Y = np.meshgrid(x_grid, y_grid)

    # 1. Velocity / Mach + Streamlines figure (64-level smooth contourf + exact CAD polygon)
    fig, ax = plt.subplots(figsize=(10.5, 4.4), dpi=300)
    vel_data = spd_arr[z_mid] if is_compressible else (spd_arr[z_mid] / u_ref)
    vmax = max(2.6 if is_compressible else 1.5, float(np.percentile(vel_data, 99.5)))
    levels_v = np.linspace(0.0, vmax, 64)
    cf = ax.contourf(X, Y, vel_data, levels=levels_v, cmap="inferno" if is_compressible else "turbo", extend="max")
    ax.streamplot(
        x_grid, y_grid, u_arr[z_mid], v_arr[z_mid],
        color=(1, 1, 1, 0.58), density=1.7, linewidth=0.85, arrowsize=0.9
    )
    draw_cad_polygons(ax, cad_loops)
    ax.annotate("U_inf ->", xy=(0.11 * lx, 0.90 * ly), fontsize=8.5, fontweight="bold", color="#ffffff",
                bbox=dict(boxstyle="round,pad=0.25", facecolor="#141413", edgecolor="none", alpha=0.65), zorder=7)
    cb = fig.colorbar(cf, ax=ax, fraction=0.032, pad=0.025)
    cb.set_label("Mach Number" if is_compressible else "Normalized Speed |V| / U_inf", fontsize=9.5)
    ax.set_title(f"{title} ({nx}x{ny}x{nz}): Mid-Plane Flow Field & Streamlines", fontsize=11.5, fontweight="bold")
    ax.set_xlabel("Streamwise x (m)")
    ax.set_ylabel("Vertical y (m)")
    ax.set_xlim(0.0, lx)
    ax.set_ylim(0.0, ly)
    plt.tight_layout()
    plt.savefig(os.path.join(WEB_IMG_3D_DIR, f"{case_id}_velocity.png"), dpi=300)
    plt.close(fig)

    # 2. Signed Cp figure (64-level smooth contourf + exact CAD polygon)
    fig, ax = plt.subplots(figsize=(10.5, 4.4), dpi=300)
    cp_slice = cp_arr[z_mid]
    solid_slice = solid_arr[z_mid] > 0
    cp_lim = float(np.percentile(np.abs(cp_slice[~solid_slice]), 98.5)) if np.any(~solid_slice) else 1.5
    cp_lim = max(cp_lim, 0.8)
    levels_cp = np.linspace(-cp_lim, cp_lim, 64)
    cf = ax.contourf(X, Y, np.clip(cp_slice, -cp_lim, cp_lim), levels=levels_cp, cmap="RdBu_r", extend="both")
    ax.contour(X, Y, cp_slice, levels=12, colors="#141413", linewidths=0.45, alpha=0.45)
    draw_cad_polygons(ax, cad_loops)
    cb = fig.colorbar(cf, ax=ax, fraction=0.032, pad=0.025)
    cb.set_label("Pressure Coefficient Cp", fontsize=9.5)
    ax.set_title(f"{title}: Mid-Plane Pressure Coefficient Cp", fontsize=11.5, fontweight="bold")
    ax.set_xlabel("Streamwise x (m)")
    ax.set_ylabel("Vertical y (m)")
    ax.set_xlim(0.0, lx)
    ax.set_ylim(0.0, ly)
    plt.tight_layout()
    plt.savefig(os.path.join(WEB_IMG_3D_DIR, f"{case_id}_cp.png"), dpi=300)
    plt.close(fig)

    # 3. Quantitative curve
    fig, ax = plt.subplots(figsize=(9.5, 3.8), dpi=300)
    if is_compressible:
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
        meta, snap, surf, raw_tris, u, v, spd, cp, sol = export_paraview_mesh_json(cid, title, stl, lx, ly, lz, is_comp)
        plot_3d_case_figures(cid, title, lx, ly, lz, meta, raw_tris, u, v, spd, cp, sol, is_comp)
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

    os.makedirs(WEB_IMG_BENCH_DIR, exist_ok=True)
    shutil.copyfile(os.path.join(WEB_IMG_3D_DIR, "bench_3d_sphere_stl_re100_velocity.png"), os.path.join(WEB_IMG_BENCH_DIR, "3d_sphere_re100.png"))
    shutil.copyfile(os.path.join(WEB_IMG_3D_DIR, "bench_3d_ahmed_25deg_velocity.png"), os.path.join(WEB_IMG_BENCH_DIR, "3d_ahmed_25deg.png"))
    plot_drs_comparison()

    with open("web/public/assets/data/metrics_summary.json", "w") as f:
        json.dump(summary, f, indent=2)
    print("ALL HIGH-RES CAD-SLICED ASSETS GENERATED.")
