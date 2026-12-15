#!/usr/bin/env python3
"""Generate watertight binary STL geometries for the 4 flagship 3D CFD case studies."""

import os
import struct
import numpy as np


def write_binary_stl(path: str, triangles: np.ndarray, header_text: str = "AK-Vortex 3D Flagship CAD"):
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


def loft_closed_sections(sections: list[np.ndarray]) -> np.ndarray:
    """Loft a list of 3D closed cross-sections (each shape (N, 3)) and cap both ends."""
    tris = []
    n = len(sections[0])

    s0 = sections[0]
    c0 = s0.mean(axis=0)
    for i in range(n):
        j = (i + 1) % n
        tris.append([c0, s0[j], s0[i]])

    for k in range(len(sections) - 1):
        a = sections[k]
        b = sections[k + 1]
        for i in range(n):
            j = (i + 1) % n
            tris.append([a[i], a[j], b[j]])
            tris.append([a[i], b[j], b[i]])

    s1 = sections[-1]
    c1 = s1.mean(axis=0)
    for i in range(n):
        j = (i + 1) % n
        tris.append([c1, s1[i], s1[j]])

    return np.array(tris, dtype=np.float64)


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


def revolve_profile_x(profile_xr: list[tuple[float, float]], cy: float, cz: float, n_theta: int = 40) -> np.ndarray:
    """
    Revolve an open meridian profile (x, r) from nose (r=0) to tail (r=0) around X-axis.
    Profile must start at r=0 (nose) and end at r=0 (aft).
    """
    thetas = np.linspace(0.0, 2.0 * np.pi, n_theta, endpoint=False)
    tris = []
    for k in range(len(profile_xr) - 1):
        x0, r0 = profile_xr[k]
        x1, r1 = profile_xr[k + 1]
        for i in range(n_theta):
            j = (i + 1) % n_theta
            c0, s0 = np.cos(thetas[i]), np.sin(thetas[i])
            c1, s1 = np.cos(thetas[j]), np.sin(thetas[j])
            p00 = [x0, cy + r0 * c0, cz + r0 * s0]
            p01 = [x0, cy + r0 * c1, cz + r0 * s1]
            p10 = [x1, cy + r1 * c0, cz + r1 * s0]
            p11 = [x1, cy + r1 * c1, cz + r1 * s1]
            if r0 < 1e-9 and r1 > 1e-9:
                tris.append([p00, p11, p10])
            elif r1 < 1e-9 and r0 > 1e-9:
                tris.append([p00, p01, p10])
            elif r0 >= 1e-9 and r1 >= 1e-9:
                tris.append([p00, p01, p11])
                tris.append([p00, p11, p10])
    return np.array(tris, dtype=np.float64)


def rotate_tris_pitch(tris: np.ndarray, angle_deg: float, cx: float, cy: float) -> np.ndarray:
    """Pitch capsule nose UP (+Y for dx < 0) by angle_deg about (cx, cy)."""
    rad = np.deg2rad(angle_deg)
    c, s = np.cos(rad), np.sin(rad)
    out = tris.copy()
    dx = tris[:, :, 0] - cx
    dy = tris[:, :, 1] - cy
    out[:, :, 0] = cx + dx * c + dy * s
    out[:, :, 1] = cy - dx * s + dy * c
    return out


def make_reentry_capsule(aoa_deg: float) -> np.ndarray:
    """
    Blunt spherical-segment heatshield re-entry capsule with 4 RCS thruster pods.
    Domain: 2.4 x 1.0 x 1.0, capsule centered near (0.95, 0.50, 0.50).
    """
    cy, cz = 0.50, 0.50
    # Spherical-segment heatshield facing -X: nose at x=0.65, base R=0.22 at x=0.76
    prof = []
    n_hs = 10
    for i in range(n_hs + 1):
        t = i / n_hs
        ang = t * (np.pi * 0.42)
        # Blunt spherical cap
        x = 0.65 + 0.11 * (1.0 - np.cos(ang)) / (1.0 - np.cos(np.pi * 0.42))
        r = 0.22 * np.sin(ang) / np.sin(np.pi * 0.42)
        prof.append((x, r))
    # Rounded shoulder
    prof.append((0.785, 0.225))
    prof.append((0.815, 0.215))
    # 30 deg conical crew backshell tapering to x=1.18
    prof.append((0.99, 0.155))
    prof.append((1.18, 0.088))
    # Aft docking collar
    prof.append((1.18, 0.085))
    prof.append((1.26, 0.085))
    prof.append((1.26, 0.0))

    parts = [revolve_profile_x(prof, cy, cz, n_theta=44)]

    # 4 protruding RCS thruster pods at 45, 135, 225, 315 deg on backshell
    for deg in (45.0, 135.0, 225.0, 315.0):
        ang = np.deg2rad(deg)
        ca, sa = np.cos(ang), np.sin(ang)
        # Pod radial center at r = 0.145, x in [0.95, 1.12]
        r_pod = 0.155
        py = cy + r_pod * ca
        pz = cz + r_pod * sa
        pod = make_box_tris(0.95, 1.13, py - 0.032, py + 0.032, pz - 0.032, pz + 0.032)
        parts.append(pod)

    capsule = np.vstack(parts)
    if abs(aoa_deg) > 1e-6:
        capsule = rotate_tris_pitch(capsule, aoa_deg, cx=0.95, cy=0.50)
    return capsule


def make_dsi_sduct(with_vg: bool) -> np.ndarray:
    """
    Watertight open-ended 3D S-duct diffuser with forward 3D DSI compression bump.
    Domain: 2.4 x 1.0 x 1.0.
    """
    n_x = 28
    n_theta = 40
    xs = np.linspace(0.65, 1.65, n_x)
    thetas = np.linspace(0.0, 2.0 * np.pi, n_theta, endpoint=False)
    r_in = 0.135
    r_out = 0.185
    cz = 0.50

    def y_centerline(x: float) -> float:
        t = (x - 0.65) / 1.00
        return 0.38 + 0.20 * 0.5 * (1.0 - np.cos(np.pi * t))

    inner_rings = []
    outer_rings = []
    for x in xs:
        yc = y_centerline(x)
        in_ring = np.column_stack([
            np.full(n_theta, x),
            yc + r_in * np.cos(thetas),
            cz + r_in * np.sin(thetas),
        ])
        out_ring = np.column_stack([
            np.full(n_theta, x),
            yc + r_out * np.cos(thetas),
            cz + r_out * np.sin(thetas),
        ])
        inner_rings.append(in_ring)
        outer_rings.append(out_ring)

    tris = []
    # Outer wall (outward normals)
    for k in range(n_x - 1):
        a, b = outer_rings[k], outer_rings[k + 1]
        for i in range(n_theta):
            j = (i + 1) % n_theta
            tris.append([a[i], b[j], a[j]])
            tris.append([a[i], b[i], b[j]])

    # Inner wall (normals pointing into the open duct bore)
    for k in range(n_x - 1):
        a, b = inner_rings[k], inner_rings[k + 1]
        for i in range(n_theta):
            j = (i + 1) % n_theta
            tris.append([a[i], a[j], b[j]])
            tris.append([a[i], b[j], b[i]])

    # Front cowl lip (x = 0.65, normal facing -X)
    a_in, a_out = inner_rings[0], outer_rings[0]
    for i in range(n_theta):
        j = (i + 1) % n_theta
        tris.append([a_in[i], a_out[j], a_in[j]])
        tris.append([a_in[i], a_out[i], a_out[j]])

    # Rear AIP lip (x = 1.65, normal facing +X)
    b_in, b_out = inner_rings[-1], outer_rings[-1]
    for i in range(n_theta):
        j = (i + 1) % n_theta
        tris.append([b_in[i], b_in[j], b_out[j]])
        tris.append([b_in[i], b_out[j], b_out[i]])

    parts = [np.array(tris, dtype=np.float64)]

    # Forward 3D DSI compression bump ahead of lower cowl lip (x in [0.42, 0.70], y around 0.23)
    n_u, n_v = 14, 24
    bump_tris = []
    for i in range(n_u):
        u0 = np.pi * i / n_u
        u1 = np.pi * (i + 1) / n_u
        for j in range(n_v):
            v0 = 2.0 * np.pi * j / n_v
            v1 = 2.0 * np.pi * (j + 1) / n_v

            def bump_pt(u, v):
                return [
                    0.56 + 0.14 * np.cos(u),
                    0.23 + 0.065 * np.sin(u) * np.cos(v),
                    cz + 0.11 * np.sin(u) * np.sin(v),
                ]

            p00, p10 = bump_pt(u0, v0), bump_pt(u1, v0)
            p11, p01 = bump_pt(u1, v1), bump_pt(u0, v1)
            if i > 0:
                bump_tris.append([p00, p10, p11])
            if i < n_u - 1:
                bump_tris.append([p00, p11, p01])
    parts.append(np.array(bump_tris, dtype=np.float64))

    if with_vg:
        # 4 angled internal vortex-generator vanes along lower curved bend (x in [0.90, 1.18])
        for z_off, yaw_deg in [(-0.065, 16.0), (-0.025, 14.0), (0.025, -14.0), (0.065, -16.0)]:
            vx0, vx1 = 0.90, 1.16
            ym = y_centerline(0.5 * (vx0 + vx1))
            y_bot = ym - r_in - 0.015
            y_top = ym - r_in + 0.042
            # Small angled vane in (x, z)
            rad = np.deg2rad(yaw_deg)
            cz_v = cz + z_off
            cx_v = 0.5 * (vx0 + vx1)
            half_l, half_t = 0.11, 0.012
            quad = np.array([
                [-half_l, -half_t],
                [half_l, -half_t],
                [half_l, half_t],
                [-half_l, half_t],
            ])
            ca, sa = np.cos(rad), np.sin(rad)
            gx = cx_v + quad[:, 0] * ca - quad[:, 1] * sa
            gz = cz_v + quad[:, 0] * sa + quad[:, 1] * ca
            vg_tris = loft_closed_sections([
                np.column_stack([gx, np.full(4, y_bot), gz]),
                np.column_stack([gx, np.full(4, y_top), gz]),
            ])
            parts.append(vg_tris)

    return np.vstack(parts)


def make_venturi_diffuser(straked: bool) -> np.ndarray:
    """
    Formula-style underbody ground-effect study suspended above y=0.
    - straked=False: Baseline Flat Floor (0 deg rear exit)
    - straked=True: Venturi Tunnel + 15 deg Straked Rear Diffuser
    Domain: 2.5 x 1.0 x 1.0.
    """
    x_pts = np.linspace(0.40, 1.78, 36)
    y_bot = []
    y_top = []
    for x in x_pts:
        if x < 0.78:
            t = (x - 0.40) / (0.78 - 0.40)
            yb = 0.21 - 0.085 * 0.5 * (1.0 - np.cos(np.pi * t))
        elif x <= 1.15 or not straked:
            yb = 0.125
        else:
            yb = 0.125 + (x - 1.15) * np.tan(np.deg2rad(15.0))
        tc = (x - 0.40) / (1.78 - 0.40)
        yt = 0.24 + 0.075 * tc
        y_bot.append(yb)
        y_top.append(max(yt, yb + 0.03))

    loop_2d = np.vstack([
        np.column_stack([x_pts, y_bot]),
        np.column_stack([x_pts[::-1], y_top[::-1]]),
    ])

    zs = np.linspace(0.18, 0.82, 12)
    sections = [
        np.column_stack([loop_2d[:, 0], loop_2d[:, 1], np.full(len(loop_2d), zv)])
        for zv in zs
    ]
    parts = [loft_closed_sections(sections)]

    if straked:
        # 2 sleek low-profile rear diffuser strakes at z=0.38, 0.62 (no bulky outer endplates)
        for zc in (0.38, 0.62):
            sx = np.array([1.30, 1.77, 1.77])
            sy = np.array([0.165, 0.165, 0.286])
            parts.append(loft_closed_sections([
                np.column_stack([sx, sy, np.full(3, zc - 0.008)]),
                np.column_stack([sx, sy, np.full(3, zc + 0.008)]),
            ]))

    return np.vstack(parts)


def make_tesla_valve_forward() -> np.ndarray:
    """
    3D 3-stage Tesla valve fluidic diode inside a sealed duct block spanning x in [0.28, 2.12].
    Domain: 2.4 x 1.0 x 1.0.
    Open internal cavity: y in [0.18, 0.82], z in [0.30, 0.70].
    """
    parts = []
    x0, x1 = 0.28, 2.12
    # Outer sealing housing (non-overlapping slabs) forcing all flow through the 3D channel
    parts.append(make_box_tris(x0, x1, 0.82, 1.00, 0.00, 1.00))  # Top slab
    parts.append(make_box_tris(x0, x1, 0.00, 0.18, 0.00, 1.00))  # Bottom slab
    parts.append(make_box_tris(x0, x1, 0.1805, 0.8195, 0.00, 0.30))  # Front wall
    parts.append(make_box_tris(x0, x1, 0.1805, 0.8195, 0.70, 1.00))  # Back wall

    z_lo, z_hi = 0.3005, 0.6995  # Strictly inside [0.30, 0.70] (no shell overlap)

    def extrude_poly_z(poly_xy: np.ndarray) -> np.ndarray:
        return loft_closed_sections([
            np.column_stack([poly_xy[:, 0], poly_xy[:, 1], np.full(len(poly_xy), z_lo)]),
            np.column_stack([poly_xy[:, 0], poly_xy[:, 1], np.full(len(poly_xy), z_hi)]),
        ])

    # 3 alternating stages of Tesla islands + angled wall diverter baffles
    stage_xs = [0.56, 1.08, 1.60]
    for idx, sx in enumerate(stage_xs):
        flip = 1.0 if idx % 2 == 0 else -1.0
        yc = 0.50

        island = np.array([
            [sx, yc - flip * 0.02],
            [sx + 0.16, yc - flip * 0.13],
            [sx + 0.32, yc - flip * 0.07],
            [sx + 0.22, yc + flip * 0.05],
        ])
        if flip < 0:
            island = island[::-1]
        parts.append(extrude_poly_z(island))

        if flip > 0:
            baffle = np.array([
                [sx - 0.10, 0.1805],
                [sx + 0.12, 0.1805],
                [sx + 0.02, 0.34],
                [sx - 0.10, 0.27],
            ])
        else:
            baffle = np.array([
                [sx - 0.10, 0.8195],
                [sx - 0.10, 0.73],
                [sx + 0.02, 0.66],
                [sx + 0.12, 0.8195],
            ])
        parts.append(extrude_poly_z(baffle))

    return np.vstack(parts)


def mirror_stl_x(tris: np.ndarray, lx: float) -> np.ndarray:
    """Mirror triangles across X = lx/2 and flip winding so outward normals stay valid."""
    out = tris.copy()
    out[:, :, 0] = lx - out[:, :, 0]
    out[:, [1, 2], :] = out[:, [2, 1], :]
    return out


if __name__ == "__main__":
    write_binary_stl("cad/reentry_capsule_a0.stl", make_reentry_capsule(0.0), "Re-entry Capsule AoA 0")
    write_binary_stl("cad/reentry_capsule_a15.stl", make_reentry_capsule(15.0), "Re-entry Capsule AoA 15")
    write_binary_stl("cad/dsi_sduct_baseline.stl", make_dsi_sduct(False), "DSI S-Duct Baseline")
    write_binary_stl("cad/dsi_sduct_vg.stl", make_dsi_sduct(True), "DSI S-Duct with Vortex Generators")
    write_binary_stl("cad/venturi_diffuser_baseline.stl", make_venturi_diffuser(False), "Venturi Diffuser Baseline")
    write_binary_stl("cad/venturi_diffuser_straked.stl", make_venturi_diffuser(True), "Venturi Diffuser Straked")
    tesla_fwd = make_tesla_valve_forward()
    write_binary_stl("cad/tesla_valve_forward.stl", tesla_fwd, "Tesla Valve Forward")
    write_binary_stl("cad/tesla_valve_reverse.stl", mirror_stl_x(tesla_fwd, 2.4), "Tesla Valve Reverse")
