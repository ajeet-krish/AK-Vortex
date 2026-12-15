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


def read_case_u_ref(case_id: str, is_compressible: bool) -> float:
    case_path = os.path.join("cases", f"{case_id}.json")
    if os.path.exists(case_path):
        with open(case_path) as f:
            cfg = json.load(f)
        fluid = cfg.get("fluid", {})
        if is_compressible:
            return float(fluid.get("mach", fluid.get("u_inflow", 2.5)))
        return float(fluid.get("u_inflow", 0.06))
    return 2.5 if is_compressible else 0.06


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
    u_ref = read_case_u_ref(case_id, is_compressible)
    if is_compressible:
        spd_arr = read_mach_3d(out_dir, (nz, ny, nx))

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
    u_ref = read_case_u_ref(case_id, is_compressible)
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
        pr_line = 1.0 + 0.5 * 1.4 * (u_ref ** 2) * cp_arr[z_mid, ny // 2, :]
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


def export_reentry_fsi_handoff():
    """Export CrucibleFEA one-way FSI surface pressure load handoff for Re-entry Capsule (AoA=15)."""
    cid = "3d_reentry_capsule_a15"
    out_dir = os.path.join("output", cid)
    with open(os.path.join(out_dir, "surface_cp.json")) as f:
        surf = json.load(f)
    with open(os.path.join(out_dir, "meta.json")) as f:
        meta = json.load(f)

    p_inf = float(surf["p_inf"])
    q_inf = float(surf["q_inf"])
    samples = surf["samples"]

    # Map normalized solver pressures to physical re-entry dynamic pressure (q_inf_phys = 45,000 Pa at Ma=3.0)
    p_inf_phys = 12000.0
    q_inf_phys = 0.5 * 1.4 * p_inf_phys * (3.0 ** 2)

    faces = []
    f_total = np.zeros(3, dtype=np.float64)
    p_gauge_max = -1e18
    p_gauge_min = 1e18
    for s in samples:
        cp = float(s["cp"])
        n = np.array([s["nx"], s["ny"], s["nz"]], dtype=np.float64)
        area_m2 = float(s["area"])
        p_gauge = cp * q_inf_phys
        p_abs = p_inf_phys + p_gauge
        p_gauge_max = max(p_gauge_max, p_gauge)
        p_gauge_min = min(p_gauge_min, p_gauge)
        f_total += (-p_gauge * area_m2) * n
        faces.append({
            "centroid": [s["x"], s["y"], s["z"]],
            "normal": [s["nx"], s["ny"], s["nz"]],
            "area_m2": round(area_m2, 6),
            "cp": round(cp, 4),
            "p_gauge_pa": round(p_gauge, 2),
            "p_abs_pa": round(p_abs, 2),
        })

    fsi_payload = {
        "schema": "ak-vortex-crucible-fsi-v1",
        "source_case": cid,
        "mach": 3.0,
        "aoa_deg": 15.0,
        "p_inf_pa": p_inf_phys,
        "q_inf_pa": round(q_inf_phys, 2),
        "n_surface_faces": len(faces),
        "peak_stagnation_gauge_pa": round(p_gauge_max, 2),
        "min_wake_gauge_pa": round(p_gauge_min, 2),
        "integrated_force_n": [round(float(x), 2) for x in f_total],
        "cd": round(meta["cd"], 4),
        "cl": round(meta["cl"], 4),
        "faces": faces,
    }
    fsi_path = os.path.join(out_dir, "fsi_surface_loads.json")
    with open(fsi_path, "w") as f:
        json.dump(fsi_payload, f)

    summary_payload = {k: v for k, v in fsi_payload.items() if k != "faces"}
    os.makedirs(WEB_DATA_DIR, exist_ok=True)
    with open(os.path.join(WEB_DATA_DIR, f"{cid}_fsi.json"), "w") as f:
        json.dump(summary_payload, f, indent=2)
    print(f"Exported CrucibleFEA FSI handoff: {fsi_path} (faces={len(faces)}, peak_dp={p_gauge_max:.1f} Pa)")
    return summary_payload


def plot_reentry_capsule_study():
    """Numerical Schlieren (|grad rho|) and force comparison for Re-entry Capsule AoA=0 vs AoA=15."""
    cases = [
        ("3d_reentry_capsule_a0", "cad/reentry_capsule_a0.stl", "AoA = 0 deg (Ballistic Trim)"),
        ("3d_reentry_capsule_a15", "cad/reentry_capsule_a15.stl", "AoA = 15 deg (Lifting Re-entry)"),
    ]
    fig, axes = plt.subplots(1, 2, figsize=(12.0, 4.4), dpi=300)
    dx = 2.4 / 144.0
    dy = 1.0 / 68.0
    R_cap = 0.22
    billig_delta_r = 0.143 * np.exp(3.24 / (3.0 ** 2))
    measured_standoffs = {}

    for ax, (cid, stl_path, label) in zip(axes, cases):
        snap, _u, _v, _w, _spd, rho, _p, sol = read_snapshot_3d(os.path.join("output", cid))
        nz, ny, nx = snap["nz"], snap["ny"], snap["nx"]
        z_mid = nz // 2
        rho_sl = rho[z_mid].copy()
        grad_y, grad_x = np.gradient(rho_sl, dy, dx)
        schlieren = np.sqrt(grad_x ** 2 + grad_y ** 2)
        schlieren[sol[z_mid] > 0] = 0.0
        vmax = float(np.percentile(schlieren, 99.0))
        x_grid = np.linspace(0.0, 2.4, nx)
        y_grid = np.linspace(0.0, 1.0, ny)
        X, Y = np.meshgrid(x_grid, y_grid)
        ax.contourf(X, Y, np.clip(schlieren, 0.0, vmax), levels=64, cmap="bone_r")
        tris = read_binary_stl(stl_path)
        loops = slice_stl_polygons(tris, (z_mid + 0.5) / nz * 1.0)
        draw_cad_polygons(ax, loops)

        # Measure bow shock x-location along centerline (y = ny//2) ahead of nose
        rho_line = rho_sl[ny // 2, :]
        sol_line = sol[z_mid, ny // 2, :]
        nose_idx = int(np.argmax(sol_line > 0))
        shock_idx = int(np.argmax(rho_line[:max(nose_idx, 1)] > 1.35 * rho_line[2]))
        if nose_idx > shock_idx > 0:
            delta_m = (nose_idx - shock_idx) * dx
            measured_standoffs[cid] = round(float(delta_m / R_cap), 3)
            ax.axvline(shock_idx * dx, color="#b83a2d", ls="--", lw=1.1, alpha=0.85)
            ax.text(0.04, 0.91, f"delta/R = {measured_standoffs[cid]:.3f} (Billig: {billig_delta_r:.3f})",
                    transform=ax.transAxes, fontsize=8.5, fontweight="bold", color="#b83a2d",
                    bbox=dict(boxstyle="round,pad=0.25", facecolor="#ffffff", edgecolor="#b83a2d", alpha=0.85))

        ax.set_title(f"{label} (Ma = 3.0)", fontsize=10.5, fontweight="bold")
        ax.set_xlabel("Streamwise x (m)")
        ax.set_ylabel("Vertical y (m)")
        ax.set_xlim(0.25, 1.95)
        ax.set_ylim(0.05, 0.95)

    plt.suptitle("Numerical Schlieren |grad rho|: Detached Bow Shock & Wake Expansion", fontsize=12, fontweight="bold")
    plt.tight_layout()
    plt.savefig(os.path.join(WEB_IMG_3D_DIR, "reentry_capsule_schlieren.png"), dpi=300)
    plt.close(fig)

    with open("output/3d_reentry_capsule_a0/meta.json") as f:
        m0 = json.load(f)
    with open("output/3d_reentry_capsule_a15/meta.json") as f:
        m15 = json.load(f)
    fig, axes = plt.subplots(1, 2, figsize=(10.2, 3.8), dpi=300)
    labels = ["AoA = 0 deg", "AoA = 15 deg"]
    x = np.arange(2)
    w = 0.34
    b1 = axes[0].bar(x - w / 2, [m0["cd"], m15["cd"]], width=w, label="Wave + Base Drag (Cd)", color="#1b4965")
    b2 = axes[0].bar(x + w / 2, [abs(m0["cl"]), abs(m15["cl"])], width=w, label="|Lift| (|Cl|)", color="#b83a2d")
    axes[0].set_xticks(x)
    axes[0].set_xticklabels(labels)
    axes[0].set_ylabel("Force Coefficient")
    axes[0].set_title("Aerodynamic Force Comparison (Ma = 3.0)", fontsize=10.5, fontweight="bold")
    axes[0].grid(axis="y", alpha=0.3)
    axes[0].legend(fontsize=8.5)
    for b in list(b1) + list(b2):
        axes[0].text(b.get_x() + b.get_width() / 2, b.get_height() + 0.025, f"{b.get_height():.3f}", ha="center", fontsize=8.5)

    ld_vals = [abs(m0["cl"]) / max(m0["cd"], 1e-6), abs(m15["cl"]) / max(m15["cd"], 1e-6)]
    b3 = axes[1].bar(labels, ld_vals, width=0.45, color=["#6e6c66", "#1b7f5a"])
    axes[1].set_ylabel("Cross-Range |L / D|")
    axes[1].set_title("Hypersonic / Supersonic Trim Efficiency", fontsize=10.5, fontweight="bold")
    axes[1].grid(axis="y", alpha=0.3)
    for b in b3:
        axes[1].text(b.get_x() + b.get_width() / 2, b.get_height() + 0.002, f"{b.get_height():.4f}", ha="center", fontsize=8.5)
    plt.tight_layout()
    plt.savefig(os.path.join(WEB_IMG_3D_DIR, "reentry_capsule_comparison.png"), dpi=300)
    plt.close(fig)
    return {"billig_delta_r": round(float(billig_delta_r), 3), "measured_delta_r": measured_standoffs}


def plot_dsi_sduct_study():
    """Aerodynamic Interface Plane (AIP, x=1.55) cross-sectional Mach distortion for DSI S-Duct."""
    cases = [
        ("3d_dsi_sduct_baseline", "Baseline Smooth S-Duct"),
        ("3d_dsi_sduct_vg", "S-Duct w/ 4 Vortex Generators"),
    ]
    fig, axes = plt.subplots(1, 2, figsize=(10.5, 4.3), dpi=300)
    aip_stats = {}
    for ax, (cid, label) in zip(axes, cases):
        out_dir = os.path.join("output", cid)
        snap, _u, _v, _w, _spd, _rho, p_arr, sol = read_snapshot_3d(out_dir)
        nx, ny, nz = snap["nx"], snap["ny"], snap["nz"]
        ma_arr = read_mach_3d(out_dir, (nz, ny, nx))
        ix_aip = int(1.55 / 2.4 * nx)
        ma_slice = ma_arr[:, :, ix_aip]
        sol_slice = sol[:, :, ix_aip]

        # Extract internal bore mask centered around (y=0.57, z=0.50), r <= 0.13
        yy = np.linspace(0.0, 1.0, ny)[:, None]
        zz = np.linspace(0.0, 1.0, nz)[None, :]
        # Note ma_slice shape is (nz, ny)
        zg = np.linspace(0.0, 1.0, nz)[:, None]
        yg = np.linspace(0.0, 1.0, ny)[None, :]
        bore = (((yg - 0.57) ** 2 + (zg - 0.50) ** 2) <= 0.135 ** 2) & (sol_slice == 0)
        ma_bore = ma_slice[bore]
        mean_ma = float(ma_bore.mean()) if ma_bore.size else 0.0
        std_ma = float(ma_bore.std()) if ma_bore.size else 0.0
        p_bore = p_arr[:, :, ix_aip][bore]
        dc_idx = float((p_bore.max() - p_bore.min()) / max(abs(p_bore.mean()), 1e-6)) if p_bore.size else 0.0
        aip_stats[cid] = {"mean_mach": round(mean_ma, 4), "mach_std": round(std_ma, 4), "p_spread": round(dc_idx, 4)}

        Y_g, Z_g = np.meshgrid(np.linspace(0.0, 1.0, ny), np.linspace(0.0, 1.0, nz))
        cf = ax.contourf(Z_g, Y_g, ma_slice, levels=np.linspace(0.0, 1.85, 64), cmap="inferno", extend="max")
        ax.contour(Z_g, Y_g, sol_slice, levels=[0.5], colors="#ffffff", linewidths=1.5)
        ax.set_xlim(0.25, 0.75)
        ax.set_ylim(0.32, 0.82)
        ax.set_aspect("equal")
        ax.set_xlabel("Spanwise z (m)")
        ax.set_ylabel("Vertical y (m)")
        ax.set_title(f"{label}\nAIP Mean Ma = {mean_ma:.3f}, std = {std_ma:.3f}", fontsize=10, fontweight="bold")
        fig.colorbar(cf, ax=ax, fraction=0.046, pad=0.03, label="Mach Number")

    plt.suptitle("DSI S-Duct Compressor Face / AIP (x = 1.55 m) Flow Uniformity", fontsize=11.5, fontweight="bold")
    plt.tight_layout()
    plt.savefig(os.path.join(WEB_IMG_3D_DIR, "dsi_sduct_aip.png"), dpi=300)
    plt.close(fig)
    return aip_stats


def plot_venturi_diffuser_study():
    """Underbody centerline Cp(x) suction curve and force/efficiency comparison for Venturi Diffuser."""
    with open("output/3d_venturi_diffuser_baseline/meta.json") as f:
        mb = json.load(f)
    with open("output/3d_venturi_diffuser_straked/meta.json") as f:
        ms = json.load(f)

    fig, axes = plt.subplots(1, 2, figsize=(11.2, 4.1), dpi=300)
    for cid, label, col, ls in [
        ("3d_venturi_diffuser_baseline", "Baseline Flat Floor", "#6e6c66", "--"),
        ("3d_venturi_diffuser_straked", "Venturi + 15 deg Straked Diffuser", "#1b4965", "-"),
    ]:
        out_dir = os.path.join("output", cid)
        snap, _u, _v, _w, _spd, _rho, p_arr, sol = read_snapshot_3d(out_dir)
        with open(os.path.join(out_dir, "surface_cp.json")) as f:
            surf = json.load(f)
        nx, ny, nz = snap["nx"], snap["ny"], snap["nz"]
        z_mid = nz // 2
        iy_probe = int(0.08 * ny)
        cp_arr = (p_arr - surf["p_inf"]) / max(surf["q_inf"], 1e-8)
        x_grid = np.linspace(0.0, 2.5, nx)
        axes[0].plot(x_grid, cp_arr[z_mid, iy_probe, :], label=label, color=col, lw=2.0, ls=ls)

    axes[0].axhline(0.0, color="#141413", lw=0.8, alpha=0.4)
    axes[0].axvspan(0.78, 1.15, color="#1b4965", alpha=0.07, label="Venturi Throat Zone")
    axes[0].axvspan(1.15, 1.78, color="#1b7f5a", alpha=0.07, label="Diffuser Expansion Zone")
    axes[0].set_xlim(0.2, 2.1)
    axes[0].set_xlabel("Streamwise x (m)")
    axes[0].set_ylabel("Underbody Pressure Coefficient Cp")
    axes[0].set_title("Underbody Ground-Effect Suction Profile (y = 0.08 m)", fontsize=10.5, fontweight="bold")
    axes[0].grid(True, alpha=0.3)
    axes[0].legend(fontsize=8)

    labels = ["Flat Floor", "Venturi + Strakes"]
    dfs = [-mb["cl"], -ms["cl"]]
    cds = [mb["cd"], ms["cd"]]
    x = np.arange(2)
    w = 0.34
    b1 = axes[1].bar(x - w / 2, dfs, width=w, label="Downforce (-Cl)", color="#1b4965")
    b2 = axes[1].bar(x + w / 2, cds, width=w, label="Drag (Cd)", color="#b83a2d")
    axes[1].axhline(0.0, color="#141413", lw=0.8)
    axes[1].set_xticks(x)
    axes[1].set_xticklabels(labels)
    axes[1].set_ylabel("Force Coefficient")
    axes[1].set_title("Downforce vs. Drag Trade-Off", fontsize=10.5, fontweight="bold")
    axes[1].grid(axis="y", alpha=0.3)
    axes[1].legend(fontsize=8.5)
    for b in list(b1) + list(b2):
        val = b.get_height()
        y_txt = val + 0.08 if val >= 0 else val - 0.22
        axes[1].text(b.get_x() + b.get_width() / 2, y_txt, f"{val:.3f}", ha="center", fontsize=8.5)

    plt.tight_layout()
    plt.savefig(os.path.join(WEB_IMG_3D_DIR, "venturi_diffuser_comparison.png"), dpi=300)
    plt.close(fig)


def plot_tesla_valve_study():
    """Axial cross-section-averaged pressure profile and diodicity for 3D Tesla Valve."""
    fig, axes = plt.subplots(1, 2, figsize=(11.0, 4.0), dpi=300)
    dps = {}
    for cid, label, col, ls in [
        ("3d_tesla_valve_forward", "Forward Flow (Low Resistance)", "#1b7f5a", "-"),
        ("3d_tesla_valve_reverse", "Reverse Flow (Diode Blocking)", "#b83a2d", "--"),
    ]:
        out_dir = os.path.join("output", cid)
        snap, _u, _v, _w, _spd, _rho, p_arr, sol = read_snapshot_3d(out_dir)
        nx, ny, nz = snap["nx"], snap["ny"], snap["nz"]
        x_grid = np.linspace(0.0, 2.4, nx)
        p_ax = np.array([
            float(p_arr[:, :, ix][sol[:, :, ix] == 0].mean()) if np.any(sol[:, :, ix] == 0) else 0.0
            for ix in range(nx)
        ])
        p_norm = p_ax - p_ax[-10]
        dps[cid] = float(p_ax[10:20].mean() - p_ax[-20:-10].mean())
        axes[0].plot(x_grid, p_norm * 1e3, label=label, color=col, lw=2.1, ls=ls)

    axes[0].axvspan(0.28, 2.12, color="#6e6c66", alpha=0.08, label="3-Stage Valve Core")
    axes[0].set_xlabel("Axial x (m)")
    axes[0].set_ylabel("Gauge Pressure p - p_out (x 1e-3 l.u.)")
    axes[0].set_title("Axial Pressure Drop Across 3-Stage Tesla Valve", fontsize=10.5, fontweight="bold")
    axes[0].grid(True, alpha=0.3)
    axes[0].legend(fontsize=8.5)

    dp_fwd = dps["3d_tesla_valve_forward"]
    dp_rev = dps["3d_tesla_valve_reverse"]
    diodicity = dp_rev / max(dp_fwd, 1e-9)
    bars = axes[1].bar(["Forward dP", "Reverse dP"], [dp_fwd * 1e3, dp_rev * 1e3], width=0.45, color=["#1b7f5a", "#b83a2d"])
    axes[1].set_ylabel("Total Pressure Drop dP (x 1e-3 l.u.)")
    axes[1].set_title(f"Fluidic Diodicity Di = dP_rev / dP_fwd = {diodicity:.3f}", fontsize=10.5, fontweight="bold")
    axes[1].grid(axis="y", alpha=0.3)
    for b in bars:
        axes[1].text(b.get_x() + b.get_width() / 2, b.get_height() + 0.8, f"{b.get_height():.2f}", ha="center", fontsize=9)

    plt.tight_layout()
    plt.savefig(os.path.join(WEB_IMG_3D_DIR, "tesla_valve_comparison.png"), dpi=300)
    plt.close(fig)
    return {"dp_forward": round(dp_fwd, 6), "dp_reverse": round(dp_rev, 6), "diodicity": round(diodicity, 4)}


if __name__ == "__main__":
    cases_3d = [
        ("3d_reentry_capsule_a0", "3D Blunt Re-entry Capsule (Ma=3.0, AoA=0)", "cad/reentry_capsule_a0.stl", 2.4, 1.0, 1.0, True),
        ("3d_reentry_capsule_a15", "3D Blunt Re-entry Capsule (Ma=3.0, AoA=15)", "cad/reentry_capsule_a15.stl", 2.4, 1.0, 1.0, True),
        ("3d_dsi_sduct_baseline", "3D DSI & S-Duct Intake (Baseline, Ma=1.6)", "cad/dsi_sduct_baseline.stl", 2.4, 1.0, 1.0, True),
        ("3d_dsi_sduct_vg", "3D DSI & S-Duct Intake (Vortex Generators, Ma=1.6)", "cad/dsi_sduct_vg.stl", 2.4, 1.0, 1.0, True),
        ("3d_venturi_diffuser_baseline", "3D Formula Underbody (Baseline Flat Floor)", "cad/venturi_diffuser_baseline.stl", 2.5, 1.0, 1.0, False),
        ("3d_venturi_diffuser_straked", "3D Formula Underbody Venturi + Straked Diffuser", "cad/venturi_diffuser_straked.stl", 2.5, 1.0, 1.0, False),
        ("3d_tesla_valve_forward", "3D 3-Stage Tesla Valve (Forward Flow)", "cad/tesla_valve_forward.stl", 2.4, 1.0, 1.0, False),
        ("3d_tesla_valve_reverse", "3D 3-Stage Tesla Valve (Reverse Flow)", "cad/tesla_valve_reverse.stl", 2.4, 1.0, 1.0, False),
        ("3d_uav_wing_winglet", "3D Swept UAV Wing with Winglet", "cad/uav_wing_winglet.stl", 2.5, 1.0, 1.2, False),
        ("3d_rear_wing_drs_closed", "3D Motorsport Rear Wing (DRS Closed)", "cad/rear_wing_drs_closed.stl", 2.5, 1.0, 1.0, False),
        ("3d_rear_wing_drs_open", "3D Motorsport Rear Wing (DRS Open)", "cad/rear_wing_drs_open.stl", 2.5, 1.0, 1.0, False),
        ("3d_ducted_fan_shroud", "3D Ducted Fan Shroud & Stators", "cad/ducted_fan_shroud.stl", 2.4, 1.0, 1.0, False),
        ("3d_finned_actuator", "3D Finned Robotics Actuator Housing", "cad/finned_actuator_housing.stl", 2.4, 1.0, 1.0, False),
        ("3d_titanium_grid_fin_m25", "3D Supersonic Titanium Grid Fin (Ma=2.5)", "cad/titanium_grid_fin.stl", 0.6, 0.45, 0.45, True),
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
    summary["reentry_analytics"] = plot_reentry_capsule_study()
    summary["reentry_fsi"] = export_reentry_fsi_handoff()
    summary["dsi_aip"] = plot_dsi_sduct_study()
    plot_venturi_diffuser_study()
    summary["tesla_analytics"] = plot_tesla_valve_study()

    with open("web/public/assets/data/metrics_summary.json", "w") as f:
        json.dump(summary, f, indent=2)
    print("ALL HIGH-RES CAD-SLICED ASSETS GENERATED.")
