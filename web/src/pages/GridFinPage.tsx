import React from 'react';
import { CfdViewport } from '../components/CfdViewport';
import {
  BooktabsTable,
  MarginNote,
  MonographChapter,
  MathBlock,
  ReportSection,
  StaticFigure,
  WideBand,
} from '../components/ReportPrimitives';
import { MathFormula } from '../components/MathFormula';

export const GridFinPage: React.FC = () => {
  return (
    <MonographChapter
      chapterLabel="Chapter 09 | High-Mach Supersonic Compressible FVM"
      title="3D Supersonic Titanium Grid Fin (Ma = 2.5)"
      lead="What happens when CrucibleFEA's titanium waffle grid fin hits Mach 2.5 supersonic flow? Using AK-Vortex's dedicated 3D Finite-Volume Euler solver (HLLC + MUSCL + SSP-RK2) on a 160x80x80 grid (1:1 physical meter scale), this study resolves bow-shock compression, cell-to-cell oblique shocks, and supersonic expansion jets."
    >
      <ReportSection number="5.1" title="Supersonic Lattice Shock Physics">
        <MarginNote label="FSI Target">
          Shared 1:1 physical-meter CAD (<code>cad/grid_fin.step</code> + <code>cad/grid_fin.msh</code> T10 structural mesh) from CrucibleFEA Chapter 07, rigid-body rotated <code>(x,y,z) {'->'} (z,x,y)</code> so the 50 mm waffle chord faces <code>+X</code> Mach 2.5 flow for Phase 5 one-way FSI coupling.
        </MarginNote>
        <p>
          Reusable launch vehicle boosters deploy titanium lattice grid fins to steer through supersonic and hypersonic
          reentry. Because standard LBM is restricted to low Mach numbers (<MathFormula tex="Ma < 0.3" />), AK-Vortex
          routes high-Mach cases to <code>vortex-compressible</code>, solving the 3D conservative Euler equations with
          Toro's HLLC Riemann solver and second-order MUSCL minmod TVD reconstruction:
        </p>
        <MathBlock
          tex="\frac{\partial \mathbf{U}}{\partial t} + \nabla \cdot \mathbf{F}(\mathbf{U}) = 0, \quad \mathbf{U} = \begin{bmatrix} \rho \\ \rho u \\ \rho v \\ \rho w \\ E \end{bmatrix}, \quad p = (\gamma - 1)\left(E - \frac{1}{2}\rho |\mathbf{u}|^2\right)"
          eqNumber="5.1"
          caption="3D compressible Euler conservation system with ideal gas equation of state (gamma = 1.4)."
        />
      </ReportSection>

      <WideBand>
        <CfdViewport
          url="./assets/data/cases3d/3d_titanium_grid_fin_m25_mesh.json"
          figureNumber="Figure 5.1"
          caption="Interactive 3D ParaView-style view of the Titanium Grid Fin at Ma=2.5: solid STL mesh with surface Mach contour (toggleable to Surface Cp and Pressure), mid-plane slice, and 3D supersonic streamlines."
          defaultField="speed"
          defaultColormap="inferno"
        />
      </WideBand>

      <StaticFigure
        src="./assets/images/cases3d/titanium_grid_fin_triptych3d.png"
        alt="Titanium grid fin 3D surface triptych"
        figureNumber="Figure 5.1b"
        caption="Static 3D surface triptych showing Ma = 2.5 Local Mach (inferno), Surface Pressure Cp (RdBu_r), and Static Pressure (viridis) on the shared CrucibleFEA lattice fin."
      />

      <StaticFigure
        src="./assets/images/cases3d/3d_titanium_grid_fin_m25_velocity.png"
        alt="Titanium Grid Fin Mach number and streamlines"
        figureNumber="Figure 5.2"
        caption="Mid-plane Mach number (inferno) showing bow-shock deceleration ahead of the lattice ribs and supersonic Prandtl-Meyer expansion downstream."
      />

      <StaticFigure
        src="./assets/images/cases3d/3d_titanium_grid_fin_m25_cp.png"
        alt="Titanium Grid Fin Cp contour"
        figureNumber="Figure 5.3"
        caption="Mid-plane pressure coefficient Cp (RdBu_r) highlighting high-pressure shock compression on the windward leading edges."
      />

      <StaticFigure
        src="./assets/images/cases3d/3d_titanium_grid_fin_m25_curve.png"
        alt="Titanium Grid Fin axial shock profile"
        figureNumber="Figure 5.4"
        caption="Centerline axial Mach and static pressure ratio p/p_inf profile across the grid fin cell."
      />

      <BooktabsTable
        tableNumber="Table 5.1"
        caption="Measured 3D compressible FVM telemetry for the CrucibleFEA Titanium Grid Fin at Ma = 2.5 (160x80x80, 300 SSP-RK2 steps)."
        columns={[
          { key: 'metric', header: 'Measurement' },
          { key: 'value', header: 'Measured Value', align: 'right', mono: true },
          { key: 'notes', header: 'Engineering Interpretation' },
        ]}
        rows={[
          { metric: 'CAD / Case Config', value: 'cad/grid_fin.step', notes: 'cases/3d_titanium_grid_fin_m25.json (shared OpenCASCADE geometry with CrucibleFEA)' },
          { metric: 'Domain Grid / Solver', value: '160x80x80 (HLLC/MUSCL)', notes: '1,024,000 cells (0.60 x 0.45 x 0.45 m) solved in 8,540 ms' },
          { metric: 'Voxelized Solid / Surface Faces', value: '7,785 / 16,220', notes: 'CrucibleFEA OpenCASCADE titanium lattice frame + root shaft (16,778 STL tris)' },
          { metric: 'Wave Drag Coefficient (Cd)', value: '1.4564', notes: 'Supersonic wave drag across leading lattice edges' },
          { metric: 'Lift Coefficient (Cl)', value: '+0.0844', notes: 'Asymmetry from lower mounting root block' },
          { metric: 'Peak Speed (a_inf = 1.0)', value: '2.8560', notes: 'Local Prandtl-Meyer expansion acceleration through lattice cells' },
        ]}
      />
    </MonographChapter>
  );
};
