import React from 'react';
import { CfdViewport } from '../components/CfdViewport';
import {
  BooktabsTable,
  MarginNote,
  MonographChapter,
  ReportSection,
  StaticFigure,
  WideBand,
} from '../components/ReportPrimitives';
import { MathBlock } from '../components/ReportPrimitives';
import { MathFormula } from '../components/MathFormula';

export const UavWingPage: React.FC = () => {
  return (
    <MonographChapter
      chapterLabel="Chapter 05 | Aerospace & UAV Aerodynamics"
      title="3D Swept UAV Wing with Blended Winglet"
      lead="How much lift and induced drag does a swept, tapered composite UAV wing generate at 6 degrees angle of attack? This 3D Metal GPU simulation resolves boundary-layer acceleration, pressure suction, and wake roll-up around a lofted NACA 2412 wing with an upturned winglet."
    >
      <ReportSection number="1.1" title="What This Part Is & Why It Matters">
        <MarginNote label="Geometry">
          NACA 2412 loft: root chord 0.38 m to tip 0.19 m, 12 deg sweep, 6 deg AoA, blended winglet.
        </MarginNote>
        <p>
          High-altitude and tactical UAV wings balance lift efficiency against induced drag caused by high-pressure air
          spilling around the wingtip into the low-pressure upper surface. Adding an upturned blended winglet diffuses
          that tip vortex and recovers spanwise lift near the outboard section.
        </p>
        <p>
          AK-Vortex ingests the watertight triangulated CAD surface directly via +X ray-cast parity voxelization onto a{' '}
          <code>160 x 64 x 72</code> Cartesian lattice (1,474 solid cells, 1,948 boundary faces) and advances 1,200
          timesteps on Apple Silicon Metal GPU in 5.15 seconds.
        </p>
      </ReportSection>

      <WideBand>
        <CfdViewport
          url="./assets/data/cases3d/3d_uav_wing_winglet_mesh.json"
          figureNumber="Figure 1.1"
          caption="Interactive 3D ParaView-style view of the swept UAV wing: solid shaded STL mesh with surface speed contour (toggleable to Surface Cp and Pressure), wireframe toggle, mid-span flow slice, and 3D RK4 streamlines."
          defaultField="speed"
          defaultColormap="turbo"
        />
      </WideBand>

      <StaticFigure
        src="./assets/images/cases3d/uav_wing_winglet_triptych3d.png"
        alt="UAV wing 3D surface speed, Cp, and pressure triptych"
        figureNumber="Figure 1.1b"
        caption="Static 3D surface triptych showing Flow Speed |V| (turbo), Surface Pressure Cp (RdBu_r), and Static Pressure (viridis) across the swept NACA 2412 wing and blended winglet."
      />

      <ReportSection number="1.2" title="Regularized D3Q19 LBM & LES Closure">
        <p>
          To maintain stability at high Reynolds numbers without artificial checkerboard oscillations, post-streaming
          populations are projected onto the second-order Hermite non-equilibrium stress tensor{' '}
          <MathFormula tex="\Pi^{(1)}_{\alpha\beta}" /> and relaxed with Smagorinsky subgrid eddy viscosity:
        </p>
        <MathBlock
          tex="f_i^{\text{out}} = f_i^{\text{eq}}(\rho, \mathbf{u}) + \left(1 - \frac{1}{\tau_{\text{eff}}}\right) \frac{w_i}{2 c_s^4} \left( c_{i\alpha} c_{i\beta} - c_s^2 \delta_{\alpha\beta} \right) \Pi^{(1)}_{\alpha\beta}"
          eqNumber="1.1"
          caption="Regularized D3Q19 collision operator with Smagorinsky LES effective relaxation time."
        />
      </ReportSection>

      <StaticFigure
        src="./assets/images/cases3d/3d_uav_wing_winglet_velocity.png"
        alt="UAV Wing mid-span velocity and streamlines"
        figureNumber="Figure 1.2"
        caption="Mid-span normalized velocity magnitude |V|/U_inf (turbo) with streamlines showing upper-surface acceleration and trailing wake deflection."
      />

      <StaticFigure
        src="./assets/images/cases3d/3d_uav_wing_winglet_cp.png"
        alt="UAV Wing mid-span Cp contour"
        figureNumber="Figure 1.3"
        caption="Mid-span pressure coefficient Cp (RdBu_r) highlighting leading-edge stagnation and upper-surface suction."
      />

      <StaticFigure
        src="./assets/images/cases3d/3d_uav_wing_winglet_curve.png"
        alt="UAV Wing wake velocity profiles"
        figureNumber="Figure 1.4"
        caption="Downstream wake streamwise velocity profiles u(y)/U_inf at x/L = 0.55, 0.70, and 0.85."
      />

      <BooktabsTable
        tableNumber="Table 1.1"
        caption="Measured 3D aerodynamic performance and solver telemetry for the swept UAV wing (160x64x72, 1,200 steps)."
        columns={[
          { key: 'metric', header: 'Measurement' },
          { key: 'value', header: 'Measured Value', align: 'right', mono: true },
          { key: 'notes', header: 'Engineering Interpretation' },
        ]}
        rows={[
          { metric: 'CAD / Case Config', value: 'cad/uav_wing_winglet.stl', notes: 'cases/3d_uav_wing_winglet.json (GPU-LBM-3D Metal + Bouzidi)' },
          { metric: 'Domain Grid / Backend', value: '224x88x96 (Metal GPU)', notes: '1,892,352 total cells solved in 12,032 ms' },
          { metric: 'Voxelized Solid / Surface Faces', value: '3,965 / 4,278', notes: 'OpenCASCADE NACA 2412 loft + Bouzidi sub-grid curved walls' },
          { metric: 'Lift Coefficient (Cl)', value: '+2.4393', notes: 'Strong positive lift from 6 deg AoA and NACA 2412 camber' },
          { metric: 'Drag Coefficient (Cd)', value: '0.7144', notes: 'Form + pressure drag at Re = 1,000' },
          { metric: 'Peak Normalized Speed', value: '0.0734 (lattice)', notes: 'Smooth subsonic acceleration over upper wing surface' },
        ]}
      />
    </MonographChapter>
  );
};
