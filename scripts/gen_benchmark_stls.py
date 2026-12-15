#!/usr/bin/env python3
"""Generate watertight binary STL geometries for Tier 2 3D V&V benchmarks."""

import os
import struct
import numpy as np


def write_binary_stl(path: str, triangles: np.ndarray, header_text: str = "AK-Vortex CAD"):
    os.makedirs(os.path.dirname(path), exist_ok=True)
    header = header_text.encode("ascii", errors="ignore")[:80].ljust(80, b"\0")
    n_tris = len(triangles)
    with open(path, "wb") as f:
        f.write(header)
        f.write(struct.pack("<I", n_tris))
        for tri in triangles:
            v0, v1, v2 = tri[0], tri[1], tri[2]
            n = np.cross(v1 - v0, v2 - v0)
            norm = np.linalg.norm(n)
            if norm > 1e-12:
                n = n / norm
            else:
                n = np.array([0.0, 0.0, 1.0])
            f.write(struct.pack("<3f", float(n[0]), float(n[1]), float(n[2])))
            for v in (v0, v1, v2):
                f.write(struct.pack("<3f", float(v[0]), float(v[1]), float(v[2])))
            f.write(struct.pack("<H", 0))
    print(f"Wrote {n_tris} triangles to {path}")


def make_uv_sphere(center, radius: float, n_lat: int = 24, n_lon: int = 48) -> np.ndarray:
    cx, cy, cz = center
    tris = []
    for i in range(n_lat):
        theta0 = np.pi * i / n_lat
        theta1 = np.pi * (i + 1) / n_lat
        for j in range(n_lon):
            phi0 = 2.0 * np.pi * j / n_lon
            phi1 = 2.0 * np.pi * (j + 1) / n_lon

            def pt(t, p):
                return np.array([
                    cx + radius * np.sin(t) * np.cos(p),
                    cy + radius * np.cos(t),
                    cz + radius * np.sin(t) * np.sin(p),
                ])

            p00 = pt(theta0, phi0)
            p10 = pt(theta1, phi0)
            p11 = pt(theta1, phi1)
            p01 = pt(theta0, phi1)

            if i > 0:
                tris.append([p00, p10, p11])
            if i < n_lat - 1:
                tris.append([p00, p11, p01])
    return np.array(tris, dtype=np.float64)


def make_ahmed_body_25deg() -> np.ndarray:
    """
    Watertight 25-degree slant-back Ahmed body centered in z=0.5,
    x in [0.55, 1.20] (L=0.65), y in [0.06, 0.24] (H=0.18), width W=0.24 (z in [0.38, 0.62]).
    """
    x0 = 0.55
    L = 0.65
    H = 0.18
    y0 = 0.06
    z0, z1 = 0.38, 0.62

    # 2D profile in (x, y) extruded along z in [z0, z1]
    slant_len = 0.22 * L
    slant_drop = slant_len * np.tan(np.deg2rad(25.0))
    x_nose_curve = x0 + 0.08 * L
    x_slant_start = x0 + L - slant_len
    x_rear = x0 + L
    y_top = y0 + H
    y_rear_top = y_top - slant_drop

    # Closed CCW polygon in (x, y)
    poly = [
        (x0, y0 + 0.04),
        (x0, y_top - 0.04),
        (x_nose_curve, y_top),
        (x_slant_start, y_top),
        (x_rear, y_rear_top),
        (x_rear, y0),
        (x_nose_curve, y0),
    ]
    n = len(poly)
    cx = sum(p[0] for p in poly) / n
    cy = sum(p[1] for p in poly) / n

    tris = []
    # Side caps (z = z0 and z = z1) via fan from centroid (convex polygon)
    for i in range(n):
        p_a = poly[i]
        p_b = poly[(i + 1) % n]
        # z = z0 face (normal -Z)
        tris.append([
            [cx, cy, z0],
            [p_b[0], p_b[1], z0],
            [p_a[0], p_a[1], z0],
        ])
        # z = z1 face (normal +Z)
        tris.append([
            [cx, cy, z1],
            [p_a[0], p_a[1], z1],
            [p_b[0], p_b[1], z1],
        ])
        # Extruded perimeter quads
        a0 = [p_a[0], p_a[1], z0]
        b0 = [p_b[0], p_b[1], z0]
        b1 = [p_b[0], p_b[1], z1]
        a1 = [p_a[0], p_a[1], z1]
        tris.append([a0, b0, b1])
        tris.append([a0, b1, a1])

    return np.array(tris, dtype=np.float64)


if __name__ == "__main__":
    write_binary_stl("cad/sphere_d025.stl", make_uv_sphere((0.6, 0.5, 0.5), 0.125), "Sphere D=0.25")
    write_binary_stl("cad/ahmed_body_25deg.stl", make_ahmed_body_25deg(), "Ahmed Body 25 deg")
