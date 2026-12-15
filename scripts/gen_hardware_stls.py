#!/usr/bin/env python3
"""Generate watertight binary STL geometries for Phase 3 3D hardware case studies."""

import os
import struct
import numpy as np


def write_binary_stl(path: str, triangles: np.ndarray, header_text: str = "AK-Vortex 3D CAD"):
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


def naca4_section(m: float, p: float, t: float, chord: float, n_pts: int = 36) -> np.ndarray:
    """Return closed CCW 2D airfoil loop (N, 2) in local (x, y) with LE at 0, TE at chord."""
    beta = np.linspace(0.0, np.pi, n_pts)
    xc = 0.5 * (1.0 - np.cos(beta))

    yt = 5.0 * t * (
        0.2969 * np.sqrt(xc)
        - 0.1260 * xc
        - 0.3516 * xc**2
        + 0.2843 * xc**3
        - 0.1036 * xc**4
    )

    yc = np.zeros_like(xc)
    dyc = np.zeros_like(xc)
    if m > 0.0 and p > 0.0:
        mask1 = xc < p
        yc[mask1] = (m / p**2) * (2.0 * p * xc[mask1] - xc[mask1] ** 2)
        dyc[mask1] = (2.0 * m / p**2) * (p - xc[mask1])
        mask2 = ~mask1
        yc[mask2] = (m / (1.0 - p) ** 2) * ((1.0 - 2.0 * p) + 2.0 * p * xc[mask2] - xc[mask2] ** 2)
        dyc[mask2] = (2.0 * m / (1.0 - p) ** 2) * (p - xc[mask2])

    theta = np.arctan(dyc)
    xu = (xc - yt * np.sin(theta)) * chord
    yu = (yc + yt * np.cos(theta)) * chord
    xl = (xc + yt * np.sin(theta)) * chord
    yl = (yc - yt * np.cos(theta)) * chord

    # Upper TE -> LE, then lower LE -> TE (skip duplicate LE/TE)
    upper = np.column_stack([xu[::-1], yu[::-1]])
    lower = np.column_stack([xl[1:-1], yl[1:-1]])
    return np.vstack([upper, lower])


def rotate_2d(pts: np.ndarray, aoa_deg: float, pivot_x: float = 0.0) -> np.ndarray:
    rad = np.deg2rad(-aoa_deg)
    c, s = np.cos(rad), np.sin(rad)
    px = pts[:, 0] - pivot_x
    py = pts[:, 1]
    return np.column_stack([px * c - py * s + pivot_x, px * s + py * c])


def loft_closed_sections(sections: list[np.ndarray]) -> np.ndarray:
    """Loft a list of 3D closed cross-sections (each shape (N, 3)) and cap both ends."""
    tris = []
    n = len(sections[0])

    # Cap start
    s0 = sections[0]
    c0 = s0.mean(axis=0)
    for i in range(n):
        j = (i + 1) % n
        tris.append([c0, s0[j], s0[i]])

    # Loft strips
    for k in range(len(sections) - 1):
        a = sections[k]
        b = sections[k + 1]
        for i in range(n):
            j = (i + 1) % n
            tris.append([a[i], a[j], b[j]])
            tris.append([a[i], b[j], b[i]])

    # Cap end
    s1 = sections[-1]
    c1 = s1.mean(axis=0)
    for i in range(n):
        j = (i + 1) % n
        tris.append([c1, s1[i], s1[j]])

    return np.array(tris, dtype=np.float64)


def make_uav_wing_winglet() -> np.ndarray:
    """
    Swept, tapered NACA 2412 UAV wing with upturned blended winglet.
    Domain: 2.5 x 1.0 x 1.2
    """
    base_2d = rotate_2d(naca4_section(0.02, 0.4, 0.14, 1.0, n_pts=28), aoa_deg=6.0, pivot_x=0.25)
    # Spanwise stations: (z, scale_chord, x_offset, y_offset)
    stations = [
        (0.24, 0.38, 0.50, 0.48),
        (0.45, 0.33, 0.54, 0.48),
        (0.68, 0.27, 0.59, 0.48),
        (0.86, 0.22, 0.63, 0.49),
        (0.92, 0.19, 0.65, 0.53),
        (0.95, 0.16, 0.67, 0.62),
    ]
    sections = []
    for z, chord, x_off, y_off in stations:
        sec = np.column_stack([
            base_2d[:, 0] * chord + x_off,
            base_2d[:, 1] * chord + y_off,
            np.full(len(base_2d), z),
        ])
        sections.append(sec)
    return loft_closed_sections(sections)


def make_box_tris(x0, x1, y0, y1, z0, z1) -> np.ndarray:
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


def make_rear_wing_drs(flap_aoa_deg: float) -> np.ndarray:
    """
    Motorsport dual-element inverted cambered rear wing + endplates.
    Domain: 2.5 x 1.0 x 1.0
    """
    z_left, z_right = 0.22, 0.78

    # Inverted NACA 4415 mainplane (negative y-camber for downforce)
    main_raw = naca4_section(0.04, 0.4, 0.15, 0.34, n_pts=24)
    main_raw[:, 1] = -main_raw[:, 1]
    main_2d = rotate_2d(main_raw, aoa_deg=-8.0, pivot_x=0.10)
    main_2d[:, 0] += 0.58
    main_2d[:, 1] += 0.48
    main_tris = loft_closed_sections([
        np.column_stack([main_2d[:, 0], main_2d[:, 1], np.full(len(main_2d), z_left)]),
        np.column_stack([main_2d[:, 0], main_2d[:, 1], np.full(len(main_2d), z_right)]),
    ])

    # Upper slotted DRS flap
    flap_raw = naca4_section(0.03, 0.4, 0.14, 0.22, n_pts=20)
    flap_raw[:, 1] = -flap_raw[:, 1]
    flap_2d = rotate_2d(flap_raw, aoa_deg=-flap_aoa_deg, pivot_x=0.04)
    flap_2d[:, 0] += 0.88
    flap_2d[:, 1] += 0.58
    flap_tris = loft_closed_sections([
        np.column_stack([flap_2d[:, 0], flap_2d[:, 1], np.full(len(flap_2d), z_left)]),
        np.column_stack([flap_2d[:, 0], flap_2d[:, 1], np.full(len(flap_2d), z_right)]),
    ])

    # Endplates (left & right)
    ep_left = make_box_tris(0.52, 1.15, 0.34, 0.72, 0.19, 0.23)
    ep_right = make_box_tris(0.52, 1.15, 0.34, 0.72, 0.77, 0.81)

    return np.vstack([main_tris, flap_tris, ep_left, ep_right])


def make_ducted_fan_shroud() -> np.ndarray:
    """
    Axisymmetric bellmouth ducted fan shroud + center nosecone hub + 4 stator struts.
    Domain: 2.4 x 1.0 x 1.0 (axis along X at y=0.5, z=0.5)
    """
    cy, cz = 0.50, 0.50
    n_theta = 36
    thetas = np.linspace(0.0, 2.0 * np.pi, n_theta, endpoint=False)

    # Shroud wall cross-section (x, r) closed loop
    wall_prof = np.array([
        [0.52, 0.23],
        [0.62, 0.20],
        [0.85, 0.19],
        [1.10, 0.20],
        [1.10, 0.25],
        [0.85, 0.26],
        [0.60, 0.27],
        [0.52, 0.26],
    ])
    n_p = len(wall_prof)
    tris = []
    for k in range(n_theta):
        t0 = thetas[k]
        t1 = thetas[(k + 1) % n_theta]
        c0, s0 = np.cos(t0), np.sin(t0)
        c1, s1 = np.cos(t1), np.sin(t1)
        for i in range(n_p):
            j = (i + 1) % n_p
            xi, ri = wall_prof[i]
            xj, rj = wall_prof[j]
            p00 = [xi, cy + ri * c0, cz + ri * s0]
            p10 = [xj, cy + rj * c0, cz + rj * s0]
            p11 = [xj, cy + rj * c1, cz + rj * s1]
            p01 = [xi, cy + ri * c1, cz + ri * s1]
            tris.append([p00, p10, p11])
            tris.append([p00, p11, p01])

    # Center bullet hub (ellipsoid along X)
    n_u, n_v = 16, 24
    for i in range(n_u):
        u0 = np.pi * i / n_u
        u1 = np.pi * (i + 1) / n_u
        for j in range(n_v):
            v0 = 2.0 * np.pi * j / n_v
            v1 = 2.0 * np.pi * (j + 1) / n_v

            def hub_pt(u, v):
                return [
                    0.82 + 0.22 * np.cos(u),
                    cy + 0.08 * np.sin(u) * np.cos(v),
                    cz + 0.08 * np.sin(u) * np.sin(v),
                ]

            p00 = hub_pt(u0, v0)
            p10 = hub_pt(u1, v0)
            p11 = hub_pt(u1, v1)
            p01 = hub_pt(u0, v1)
            if i > 0:
                tris.append([p00, p10, p11])
            if i < n_u - 1:
                tris.append([p00, p11, p01])

    # 4 radial stator struts connecting hub to shroud
    strut_h = make_box_tris(0.84, 0.94, 0.30, 0.70, 0.48, 0.52)
    strut_v = make_box_tris(0.84, 0.94, 0.48, 0.52, 0.30, 0.70)
    return np.vstack([np.array(tris, dtype=np.float64), strut_h, strut_v])


def make_finned_actuator_housing() -> np.ndarray:
    """
    Robotics actuator cylindrical housing with 6 radial cooling fins in crossflow.
    Domain: 2.4 x 1.0 x 1.0
    """
    cx, cy = 0.70, 0.50
    z0, z1 = 0.22, 0.78

    # Core cylinder extruded along Z
    n_seg = 36
    r_core = 0.15
    angles = np.linspace(0.0, 2.0 * np.pi, n_seg, endpoint=False)
    core_2d = np.column_stack([cx + r_core * np.cos(angles), cy + r_core * np.sin(angles)])
    core_tris = loft_closed_sections([
        np.column_stack([core_2d[:, 0], core_2d[:, 1], np.full(n_seg, z0)]),
        np.column_stack([core_2d[:, 0], core_2d[:, 1], np.full(n_seg, z1)]),
    ])

    # 6 radial fins around the cylinder (thick enough to resolve cleanly on grid)
    fin_parts = [core_tris]
    for k in range(6):
        ang = k * (np.pi / 3.0)
        ca, sa = np.cos(ang), np.sin(ang)
        # Local fin box: radial [0.12, 0.25], tangential [-0.022, 0.022]
        r_in, r_out = 0.12, 0.25
        w_half = 0.022
        local_quad = np.array([
            [r_in, -w_half],
            [r_out, -w_half],
            [r_out, w_half],
            [r_in, w_half],
        ])
        gx = cx + local_quad[:, 0] * ca - local_quad[:, 1] * sa
        gy = cy + local_quad[:, 0] * sa + local_quad[:, 1] * ca
        fin_tris = loft_closed_sections([
            np.column_stack([gx, gy, np.full(4, z0 + 0.03)]),
            np.column_stack([gx, gy, np.full(4, z1 - 0.03)]),
        ])
        fin_parts.append(fin_tris)

    return np.vstack(fin_parts)


if __name__ == "__main__":
    write_binary_stl("cad/uav_wing_winglet.stl", make_uav_wing_winglet(), "UAV Wing with Winglet")
    write_binary_stl("cad/rear_wing_drs_closed.stl", make_rear_wing_drs(28.0), "Rear Wing DRS Closed")
    write_binary_stl("cad/rear_wing_drs_open.stl", make_rear_wing_drs(4.0), "Rear Wing DRS Open")
    write_binary_stl("cad/ducted_fan_shroud.stl", make_ducted_fan_shroud(), "Ducted Fan Shroud")
    write_binary_stl("cad/finned_actuator_housing.stl", make_finned_actuator_housing(), "Finned Actuator Housing")
