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

export const VenturiDiffuserPage: React.FC = () => {
  return (
    <MonographChapter
      chapterLabel="Chapter 03 | Automotive & Motorsport (Metal GPU LBM)"
      title="Formula Underbody Venturi Tunnel & Straked Rear Diffuser"
      lead="Ground-effect Venturi tunnels generate the majority of modern Formula racecar downforce at a fraction of the drag of exposed wings. Using AK-Vortex's Metal GPU D3Q19 LBM solver on a 224x88x88 grid (1.73M cells), this A/B study isolates the aerodynamic impact of adding a 15 deg straked rear diffuser to a flat underbody floor."
    >
      <ReportSection number="3.1" title="Ground-Effect Venturi Suction & Diffuser Expansion">
        <MarginNote label="Downforce Gain">
          Adding the 2022+ F1 central plank, dual Venturi tunnels, forward floor-edge strakes, and 15 deg straked diffuser flips lift from Cl = +0.8077 (flat floor) to Cl = -1.1937 (net delta Cl = -2.0014) at -Cl/Cd = 1.075.
        </MarginNote>
        <p>
          Without a rear expansion diffuser, a flat underbody floor with an upward-sloped nose splitter suffers from
          positive pressure recovery under the nose and produces net positive lift (<MathFormula tex="C_L = +0.8077" />
          ). Sculpting dual Venturi tunnels around a central FIA skid plank (<MathFormula tex="x \in [0.40, 1.15]\text{ m}" />
          ), sealed by forward floor-edge strakes and expanding through a <MathFormula tex="15^\circ" /> rear
          diffuser with four longitudinal strakes, accelerates air through the throat and generates strong suction:
        </p>
        <MathBlock
          tex="C_p(x) = \frac{p(x) - p_\infty}{\frac{1}{2}\rho_\infty U_\infty^2}, \qquad \eta_{\text{aero}} = \frac{-C_L}{C_D} = 1.075"
          eqNumber="3.1"
          caption="Underbody pressure coefficient and ground-effect aerodynamic efficiency (-Cl / Cd)."
        />
      </ReportSection>

      <WideBand>
        <CfdViewport
          url="./assets/data/cases3d/3d_venturi_diffuser_straked_mesh.json"
          figureNumber="Figure 3.1"
          caption="Interactive 3D view of the Formula Underbody Venturi Tunnel + 15 deg Straked Diffuser: surface speed contour (toggleable to Surface Cp and Pressure), mid-plane flow slice, and 3D wake streamlines."
          defaultField="speed"
          defaultColormap="turbo"
        />
      </WideBand>

      <StaticFigure
        src="./assets/images/cases3d/venturi_diffuser_triptych3d.png"
        alt="Venturi diffuser 3D underbody surface triptych"
        figureNumber="Figure 3.1b"
        caption="Static 3D underbody triptych showing the central FIA plank, dual Venturi tunnels, forward floor-edge strakes, and 15 deg rear diffuser strakes vs. the baseline flat floor."
      />

      <StaticFigure
        src="./assets/images/cases3d/venturi_diffuser_comparison.png"
        alt="Venturi diffuser underbody Cp suction and force comparison"
        figureNumber="Figure 3.2"
        caption="Underbody centerline Cp(x) suction profile (y = 0.08 m) and downforce/drag comparison between the Baseline Flat Floor (Cl = +0.8077) and 2022+ F1 Venturi + Straked Diffuser (Cl = -1.1937)."
      />

      <StaticFigure
        src="./assets/images/cases3d/3d_venturi_diffuser_straked_velocity.png"
        alt="Venturi diffuser mid-plane velocity and streamlines"
        figureNumber="Figure 3.3"
        caption="Mid-plane normalized speed |V|/U_inf (turbo) and streamlines showing accelerated Venturi throat flow and clean 15 deg diffuser expansion."
      />

      <StaticFigure
        src="./assets/images/cases3d/3d_venturi_diffuser_straked_cp.png"
        alt="Venturi diffuser mid-plane Cp contour"
        figureNumber="Figure 3.4"
        caption="Mid-plane pressure coefficient Cp (RdBu_r) highlighting the intense low-pressure suction core under the Venturi throat."
      />

      <BooktabsTable
        tableNumber="Table 3.1"
        caption="Measured Metal GPU 3D LBM A/B comparison: Baseline Flat Floor vs. Venturi Tunnel + 15 deg Straked Diffuser (224x88x88, Re = 1,200)."
        columns={[
          { key: 'metric', header: 'Measurement' },
          { key: 'base', header: 'Flat Floor', align: 'right', mono: true },
          { key: 'straked', header: 'Venturi + Strakes', align: 'right', mono: true },
          { key: 'notes', header: 'Engineering Interpretation' },
        ]}
        rows={[
          { metric: 'CAD / Case Config', base: 'venturi_diffuser_baseline.stl', straked: 'venturi_diffuser_straked.stl', notes: 'cases/3d_venturi_diffuser_*.json (224x88x88, 1,734,656 cells)' },
          { metric: 'Downforce (-Cl)', base: '-0.8077', straked: '+1.1937', notes: 'Net delta Cl = -2.0014 downforce swing' },
          { metric: 'Drag Coefficient (Cd)', base: '0.8598', straked: '1.1108', notes: '+29% induced drag from high-downforce diffuser wake' },
          { metric: 'Aero Efficiency (-Cl / Cd)', base: '-0.939', straked: '1.075', notes: 'Ground-effect downforce-to-drag ratio' },
          { metric: 'Peak Speed |V| (l.u.)', base: '0.0802', straked: '0.0889', notes: '+10.8% throat acceleration over U_inf = 0.06' },
          { metric: 'Voxelized Solid / Faces', base: '85,344 / 18,840', straked: '68,199 / 23,912', notes: 'OpenCASCADE FIA plank + dual Venturi tunnels + forward/rear strakes' },
          { metric: 'Metal GPU Runtime', base: '12,924 ms', straked: '12,788 ms', notes: '1,400 D3Q19 steps on Apple Silicon Metal' },
        ]}
      />
    </MonographChapter>
  );
};
