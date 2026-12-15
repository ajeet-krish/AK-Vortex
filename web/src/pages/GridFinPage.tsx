import React from 'react';
import { CfdViewport } from '../components/CfdViewport';
import {
  BooktabsTable,
  MarginNote,
  MonographChapter,
  MathBlock,
  ReportSection,
  StaticFigure,
  StudyMetadataStrip,
  WideBand,
} from '../components/ReportPrimitives';
import { MathFormula } from '../components/MathFormula';

export const GridFinPage: React.FC = () => {
  return (
    <MonographChapter
      chapterLabel="Chapter 05 | High-Mach Supersonic Compressible FVM"
      title="3D Supersonic Titanium Grid Fin (Ma = 2.5)"
      lead="What happens when a 9-cell titanium waffle grid fin hits Mach 2.5 supersonic flow? Using AK-Vortex's dedicated 3D Finite-Volume Euler solver (HLLC + MUSCL + SSP-RK2) on a 112x56x56 grid, this study resolves bow-shock compression, cell-to-cell oblique shocks, and wave drag."
    >
      <StudyMetadataStrip
        cadFile="cad/titanium_grid_fin.stl"
        caseFile="cases/3d_titanium_grid_fin_m25.json"
        meshSummary="144 x 68 x 68 (665,856 cells)"
        solverSummary="Compressible-FVM-3D (HLLC/MUSCL, 4,765 ms)"
      />

      <ReportSection number="5.1" title="Supersonic Lattice Shock Physics">
        <MarginNote label="FSI Target">
          Top candidate for Phase 5 one-way FSI coupling with CrucibleFEA Chapter 07 (Titanium Grid Fin).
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
          caption="Interactive 3D ParaView-style view of the Titanium Grid Fin at Ma=2.5: solid STL mesh with surface Cp, mid-plane Mach/Cp slice, and 3D supersonic streamlines."
          defaultField="cp"
          defaultColormap="RdBu_r"
        />
      </WideBand>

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
        caption="Measured 3D compressible FVM telemetry for the Titanium Grid Fin at Ma = 2.5 (112x56x56, 280 SSP-RK2 steps)."
        columns={[
          { key: 'metric', header: 'Measurement' },
          { key: 'value', header: 'Measured Value', align: 'right', mono: true },
          { key: 'notes', header: 'Engineering Interpretation' },
        ]}
        rows={[
          { metric: 'Domain Grid / Solver', value: '144x68x68 (HLLC/MUSCL)', notes: '665,856 cells solved in 4,765 ms' },
          { metric: 'Voxelized Solid / Surface Faces', value: '14,968 / 10,350', notes: 'OpenCASCADE 9-cell titanium lattice frame + root shaft' },
          { metric: 'Wave Drag Coefficient (Cd)', value: '1.6707', notes: 'Supersonic wave drag across leading lattice edges' },
          { metric: 'Lift Coefficient (Cl)', value: '+0.1380', notes: 'Asymmetry from lower mounting shaft' },
          { metric: 'Peak Speed (a_inf = 1.0)', value: '3.0359', notes: 'Local expansion acceleration downstream of fin ribs' },
        ]}
      />
    </MonographChapter>
  );
};
