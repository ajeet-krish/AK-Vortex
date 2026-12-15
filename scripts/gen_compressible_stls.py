#!/usr/bin/env python3
"""Generate watertight Titanium Grid Fin STL for Phase 4 supersonic FVM study."""

import os
import struct
import numpy as np


def write_binary_stl(path: str, triangles: np.ndarray, header_text: str = "Titanium Grid Fin"):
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
            n = n / norm if norm > 1e-12 else np.array([0.0, 0.0, 1.0])
            f.write(struct.pack("<3f", float(n[0]), float(n[1]), float(n[2])))
            for v in (v0, v1, v2):
                f.write(struct.pack("<3f", float(v[0]), float(v[1]), float(v[2])))
            f.write(struct.pack("<H", 0))
    print(f"Wrote {n_tris} triangles to {path}")


def box_tris(x0, x1, y0, y1, z0, z1) -> np.ndarray:
    p000 = np.array([x0, y0, z0])
    p100 = np.array([x1, y0, z0])
    p110 = np.array([x1, y1, z0])
    p010 = np.array([x0, y1, z0])
    p001 = np.array([x0, y0, z1])
    p101 = np.array([x1, y0, z1])
    p111 = np.array([x1, y1, z1])
    p011 = np.array([x0, y1, z1])
    return np.array([
        [p000, p110, p100], [p000, p010, p110],
        [p001, p101, p111], [p001, p111, p011],
        [p000, p100, p101], [p000, p101, p001],
        [p010, p111, p110], [p010, p011, p111],
        [p000, p001, p011], [p000, p011, p010],
        [p100, p110, p111], [p100, p111, p101],
    ], dtype=np.float64)


def make_titanium_grid_fin() -> np.ndarray:
    """
    3D lattice grid fin oriented in (Y, Z) plane with chord along X in [0.60, 0.90].
    Domain: 2.4 x 1.0 x 1.0.
    Outer frame: y in [0.22, 0.78], z in [0.22, 0.78].
    4 horizontal ribs + 4 vertical ribs forming 9 open supersonic lattice cells + root shaft.
    """
    x0, x1 = 0.60, 0.90
    parts = []

    # 4 horizontal ribs (y_center at 0.24, 0.41, 0.59, 0.76, thickness 0.045)
    for yc in (0.245, 0.415, 0.585, 0.755):
        parts.append(box_tris(x0, x1, yc - 0.025, yc + 0.025, 0.22, 0.78))

    # 4 vertical ribs (z_center at 0.245, 0.415, 0.585, 0.755, thickness 0.045)
    for zc in (0.245, 0.415, 0.585, 0.755):
        parts.append(box_tris(x0, x1, 0.22, 0.78, zc - 0.025, zc + 0.025))

    # Root mounting shaft at bottom (y in [0.06, 0.24], z in [0.44, 0.56])
    parts.append(box_tris(x0 + 0.05, x1 - 0.03, 0.06, 0.24, 0.44, 0.56))

    return np.vstack(parts)


if __name__ == "__main__":
    write_binary_stl("cad/titanium_grid_fin.stl", make_titanium_grid_fin(), "Titanium Grid Fin")
