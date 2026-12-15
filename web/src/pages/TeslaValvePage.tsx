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

export const TeslaValvePage: React.FC = () => {
  return (
    <MonographChapter
      chapterLabel="Chapter 04 | Mechanical & Fluidic Systems (Metal GPU LBM)"
      title="3D Multi-Stage Tesla Valve Fluidic Diode"
      lead="Patented by Nikola Tesla in 1920, the valvular conduit achieves directional flow rectification with zero moving parts. Using AK-Vortex's Metal GPU D3Q19 LBM solver on a 224x88x64 internal duct grid (1.26M cells), we simulate a 3-stage 3D Tesla valve in forward and reverse flow to quantify internal pressure loss and fluidic diodicity."
    >
      <StudyMetadataStrip
        cadFile="cad/tesla_valve_forward.stl"
        caseFile="cases/3d_tesla_valve_forward.json"
        meshSummary="224 x 88 x 64 (1,261,568 cells)"
        solverSummary="GPU-LBM-3D (Metal, 5,269 ms)"
      />

      <ReportSection number="4.1" title="No-Moving-Parts Fluidic Rectification">
        <MarginNote label="Exact Mesh Parity">
          Both forward and reverse STL orientations voxelize to exactly 752,202 solid cells and 42,946 surface
          faces, isolating pure geometric flow asymmetry.
        </MarginNote>
        <p>
          In forward flow (<MathFormula tex="+x" />), fluid bypasses the teardrop islands along a low-curvature
          corridor with minimal recirculation. In reverse flow (<MathFormula tex="-x" />), angled wall diverter
          baffles scoop fluid into the side loops and direct opposing jets back across the main channel, dissipating
          kinetic energy and raising total pressure drop:
        </p>
        <MathBlock
          tex="\mathrm{Di} = \frac{\Delta P_{\text{reverse}}}{\Delta P_{\text{forward}}} = \frac{0.04614}{0.04391} = 1.0508"
          eqNumber="4.1"
          caption="Fluidic diodicity defined as the ratio of reverse-to-forward axial pressure drop at matched Re = 400."
        />
      </ReportSection>

      <WideBand>
        <CfdViewport
          url="./assets/data/cases3d/3d_tesla_valve_reverse_mesh.json"
          figureNumber="Figure 4.1"
          caption="Interactive 3D view of the 3-Stage Tesla Valve (Reverse Blocking Mode): internal 3D channel housing, mid-plane flow slice, and swirling loop streamlines."
          defaultField="speed"
          defaultColormap="turbo"
        />
      </WideBand>

      <StaticFigure
        src="./assets/images/cases3d/tesla_valve_comparison.png"
        alt="Tesla valve forward vs reverse axial pressure drop and diodicity"
        figureNumber="Figure 4.2"
        caption="Cross-section-averaged axial pressure drop p(x) across all three valve stages (left) and measured fluidic diodicity Di = 1.051 (right) at Re = 400."
      />

      <StaticFigure
        src="./assets/images/cases3d/3d_tesla_valve_forward_velocity.png"
        alt="Tesla valve forward flow mid-plane velocity"
        figureNumber="Figure 4.3"
        caption="Forward flow mid-plane speed |V|/U_inf (turbo) showing smooth primary-core throughput past the three teardrop dividers."
      />

      <StaticFigure
        src="./assets/images/cases3d/3d_tesla_valve_reverse_velocity.png"
        alt="Tesla valve reverse flow mid-plane velocity"
        figureNumber="Figure 4.4"
        caption="Reverse flow mid-plane speed |V|/U_inf (turbo) showing baffle-driven jet deflection and loop recirculation."
      />

      <BooktabsTable
        tableNumber="Table 4.1"
        caption="Measured Metal GPU 3D LBM comparison between Forward and Reverse flow in the 3-stage Tesla Valve (224x88x64, Re = 400)."
        columns={[
          { key: 'metric', header: 'Measurement' },
          { key: 'fwd', header: 'Forward Flow', align: 'right', mono: true },
          { key: 'rev', header: 'Reverse Flow', align: 'right', mono: true },
          { key: 'notes', header: 'Engineering Interpretation' },
        ]}
        rows={[
          { metric: 'Axial Pressure Drop dP (l.u.)', fwd: '0.043907', rev: '0.046140', notes: '+5.08% higher pressure loss in reverse direction' },
          { metric: 'Fluidic Diodicity (Di)', fwd: '1.000', rev: '1.0508', notes: 'dP_reverse / dP_forward > 1.0 confirms diode behavior' },
          { metric: 'Effective Drag (Cd)', fwd: '31.5075', rev: '33.4252', notes: '+6.09% higher internal momentum resistance in reverse' },
          { metric: 'Peak Internal Speed (l.u.)', fwd: '0.2598', rev: '0.2526', notes: '5.2x acceleration through internal 0.40 m-wide core' },
          { metric: 'Voxelized Solid / Faces', fwd: '752,202 / 42,946', rev: '752,202 / 42,946', notes: 'Exact mirrored parity across both flow directions' },
          { metric: 'Metal GPU Runtime', fwd: '5,269 ms', rev: '5,259 ms', notes: '1,400 D3Q19 steps on Apple Silicon Metal' },
        ]}
      />
    </MonographChapter>
  );
};
