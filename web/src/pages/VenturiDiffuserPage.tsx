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

export const VenturiDiffuserPage: React.FC = () => {
  return (
    <MonographChapter
      chapterLabel="Chapter 03 | Automotive & Motorsport (Metal GPU LBM)"
      title="Formula Underbody Venturi Tunnel & Straked Rear Diffuser"
      lead="Ground-effect Venturi tunnels generate the majority of modern Formula racecar downforce at a fraction of the drag of exposed wings. Using AK-Vortex's Metal GPU D3Q19 LBM solver on a 224x88x88 grid (1.73M cells), this A/B study isolates the aerodynamic impact of adding a 15 deg straked rear diffuser to a flat underbody floor."
    >
      <StudyMetadataStrip
        cadFile="cad/venturi_diffuser_straked.stl"
        caseFile="cases/3d_venturi_diffuser_straked.json"
        meshSummary="224 x 88 x 88 (1,734,656 cells)"
        solverSummary="GPU-LBM-3D (Metal, 12,213 ms)"
      />

      <ReportSection number="3.1" title="Ground-Effect Venturi Suction & Diffuser Expansion">
        <MarginNote label="Downforce Gain">
          Adding the 15 deg Venturi diffuser with twin strakes flips lift from Cl = +0.6925 (flat floor) to Cl =
          -2.5571 (net delta Cl = -3.2496) at L/D = -2.458.
        </MarginNote>
        <p>
          Without a rear expansion diffuser, a flat underbody floor with an upward-sloped nose splitter suffers from
          positive pressure recovery under the nose and produces net positive lift (<MathFormula tex="C_L = +0.6925" />
          ). Expanding the flow through a <MathFormula tex="15^\circ" /> rear diffuser bounded by two longitudinal
          strakes (<MathFormula tex="z = 0.38, 0.62\text{ m}" />) accelerates air through the Venturi throat,
          dropping the underbody pressure coefficient to <MathFormula tex="C_p \approx -1.27" />:
        </p>
        <MathBlock
          tex="C_p(x) = \frac{p(x) - p_\infty}{\frac{1}{2}\rho_\infty U_\infty^2}, \qquad \eta_{\text{aero}} = \frac{-C_L}{C_D} = 2.458"
          eqNumber="3.1"
          caption="Underbody pressure coefficient and ground-effect aerodynamic efficiency (-Cl / Cd)."
        />
      </ReportSection>

      <WideBand>
        <CfdViewport
          url="./assets/data/cases3d/3d_venturi_diffuser_straked_mesh.json"
          figureNumber="Figure 3.1"
          caption="Interactive 3D view of the Formula Underbody Venturi Tunnel + 15 deg Straked Diffuser: surface Cp suction pocket, mid-plane flow slice, and 3D wake streamlines."
          defaultField="cp"
          defaultColormap="RdBu_r"
        />
      </WideBand>

      <StaticFigure
        src="./assets/images/cases3d/venturi_diffuser_comparison.png"
        alt="Venturi diffuser underbody Cp suction and force comparison"
        figureNumber="Figure 3.2"
        caption="Underbody centerline Cp(x) suction profile (y = 0.08 m) and downforce/drag comparison between the Baseline Flat Floor (Cl = +0.6925) and Venturi + 15 deg Straked Diffuser (Cl = -2.5571)."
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
          { metric: 'Downforce (-Cl)', base: '-0.6925', straked: '+2.5571', notes: 'Net delta Cl = -3.2496 downforce swing' },
          { metric: 'Drag Coefficient (Cd)', base: '0.7821', straked: '1.0403', notes: '+33% induced drag from high-downforce diffuser wake' },
          { metric: 'Aero Efficiency (-Cl / Cd)', base: '-0.885', straked: '2.458', notes: 'Strong ground-effect downforce-to-drag ratio' },
          { metric: 'Peak Speed |V| (l.u.)', base: '0.0797', straked: '0.0881', notes: '+10.5% throat acceleration over U_inf = 0.06' },
          { metric: 'Voxelized Solid / Faces', base: '85,344 / 18,728', straked: '62,748 / 18,802', notes: '1.73M total grid cells; 2 sleek rear diffuser strakes' },
          { metric: 'Metal GPU Runtime', base: '12,331 ms', straked: '12,213 ms', notes: '1,400 D3Q19 steps on Apple Silicon Metal' },
        ]}
      />
    </MonographChapter>
  );
};
