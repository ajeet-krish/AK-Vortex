#!/usr/bin/env python3
"""Generate single-orifice fluid-domain STL benchmark geometries."""
import math
import sys
from pathlib import Path
sys.path.insert(0, "/opt/homebrew/lib")
import gmsh

ROOT = Path(__file__).resolve().parents[1]

def make(name: str, D_mm: float, ld: float, ups: float = 5.0, downs: float = 5.0, lc_mm: float = 0.25):
    D = D_mm
    L = ld * D
    W = 2.5 * D
    x_up = ups * D
    x_tot = (ups + ld + downs) * D
    gmsh.initialize()
    gmsh.option.setNumber("General.Terminal", 0)
    gmsh.model.add(name)
    up = gmsh.model.occ.addBox(0, -W / 2, -W / 2, x_up, W, W)
    dn = gmsh.model.occ.addBox(x_up + L, -W / 2, -W / 2, downs * D, W, W)
    hole = gmsh.model.occ.addCylinder(x_up, 0, 0, L, 0, 0, D / 2)
    fused, _ = gmsh.model.occ.fuse([(3, up)], [(3, dn), (3, hole)])
    gmsh.model.occ.synchronize()
    gmsh.option.setNumber("Mesh.CharacteristicLengthMin", lc_mm * 0.6)
    gmsh.option.setNumber("Mesh.CharacteristicLengthMax", lc_mm)
    gmsh.option.setNumber("Mesh.MeshSizeFromCurvature", 72)
    gmsh.option.setNumber("Mesh.ElementOrder", 1)
    gmsh.model.mesh.generate(2)
    out = ROOT / "cad" / f"{name}.stl"
    gmsh.write(str(out))
    gmsh.finalize()
    meta = {"name": name, "D_mm": D, "ld": ld, "W_mm": W, "x_total_mm": x_tot,
            "x_up_mm": x_up, "L_mm": L, "stl": str(out)}
    print(meta)
    return meta

if __name__ == "__main__":
    make("single_orifice_ld5p0", 2.8, 5.0)
    make("single_orifice_ld5p625", 3.2, 5.625)
