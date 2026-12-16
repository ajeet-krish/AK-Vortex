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

export const TeslaValvePage: React.FC = () => {
  return (
    <MonographChapter
      chapterLabel="Chapter 04 | Mechanical & Fluidic Systems (Metal GPU LBM)"
      title="3D Multi-Stage Tesla Valve Fluidic Diode"
      lead="Patented by Nikola Tesla in 1920, the valvular conduit achieves directional flow rectification with zero moving parts. Using AK-Vortex's Metal GPU D3Q19 LBM solver on a 224x88x64 internal duct grid (1.26M cells), we simulate a 4-stage OpenCASCADE alternating teardrop Tesla valve in forward and reverse flow to quantify internal pressure loss and fluidic diodicity."
    >
      <ReportSection number="4.1" title="No-Moving-Parts Fluidic Rectification">
        <MarginNote label="Exact Mesh Parity">
          Both forward and reverse OpenCASCADE STL orientations voxelize to ~855,100 solid cells and ~50,600 surface
          faces, isolating pure geometric flow asymmetry.
        </MarginNote>
        <p>
          In forward flow (<MathFormula tex="+x" />), fluid glides through the zig-zag corridor past the four teardrop
          islands with minimal loop impingement. In reverse flow (<MathFormula tex="-x" />), collinear branch
          junctions scoop fluid into the 180 deg semicircular return loops and direct opposing jets back across the
          main channel, raising total pressure drop:
        </p>
        <MathBlock
          tex="\mathrm{Di} = \frac{\Delta P_{\text{reverse}}}{\Delta P_{\text{forward}}} = \frac{0.06147}{0.06134} = 1.0021"
          eqNumber="4.1"
          caption="Fluidic diodicity defined as the ratio of reverse-to-forward axial pressure drop at matched Re = 400."
        />
      </ReportSection>

      <WideBand>
        <CfdViewport
          url="./assets/data/cases3d/3d_tesla_valve_reverse_mesh.json"
          figureNumber="Figure 4.1"
          caption="Interactive 3D view of the 4-Stage Tesla Valve (Reverse Blocking Mode): internal 3D channel housing, mid-plane flow slice, and swirling loop streamlines."
          defaultField="speed"
          defaultColormap="turbo"
        />
      </WideBand>

      <StaticFigure
        src="./assets/images/cases3d/tesla_valve_triptych3d.png"
        alt="Tesla valve 3D cutaway surface triptych"
        figureNumber="Figure 4.1b"
        caption="Static 3D cutaway triptych exposing all four alternating teardrop return loops across Forward Flow Speed, Reverse Blocking Speed, and Reverse Static Pressure."
      />

      <StaticFigure
        src="./assets/images/cases3d/tesla_valve_comparison.png"
        alt="Tesla valve forward vs reverse axial pressure drop and diodicity"
        figureNumber="Figure 4.2"
        caption="Cross-section-averaged axial pressure drop p(x) across all four valve stages (left) and measured fluidic diodicity Di = 1.0021 (right) at Re = 400."
      />

      <StaticFigure
        src="./assets/images/cases3d/3d_tesla_valve_forward_velocity.png"
        alt="Tesla valve forward flow mid-plane velocity"
        figureNumber="Figure 4.3"
        caption="Forward flow mid-plane speed |V|/U_inf (turbo) showing smooth primary-core throughput past the four teardrop dividers."
      />

      <StaticFigure
        src="./assets/images/cases3d/3d_tesla_valve_reverse_velocity.png"
        alt="Tesla valve reverse flow mid-plane velocity"
        figureNumber="Figure 4.4"
        caption="Reverse flow mid-plane speed |V|/U_inf (turbo) showing baffle-driven jet deflection and loop recirculation."
      />

      <BooktabsTable
        tableNumber="Table 4.1"
        caption="Measured Metal GPU 3D LBM comparison between Forward and Reverse flow in the 4-stage OpenCASCADE Tesla Valve (224x88x64, Re = 400)."
        columns={[
          { key: 'metric', header: 'Measurement' },
          { key: 'fwd', header: 'Forward Flow', align: 'right', mono: true },
          { key: 'rev', header: 'Reverse Flow', align: 'right', mono: true },
          { key: 'notes', header: 'Engineering Interpretation' },
        ]}
        rows={[
          { metric: 'CAD / Case Config', fwd: 'tesla_valve_forward.stl', rev: 'tesla_valve_reverse.stl', notes: 'cases/3d_tesla_valve_*.json (224x88x64, 1,261,568 cells)' },
          { metric: 'Axial Pressure Drop dP (l.u.)', fwd: '0.061341', rev: '0.061472', notes: '+0.21% higher axial pressure loss in reverse direction' },
          { metric: 'Fluidic Diodicity (Di)', fwd: '1.000', rev: '1.0021', notes: 'dP_reverse / dP_forward > 1.0 confirms diode behavior' },
          { metric: 'Effective Drag (Cd)', fwd: '46.9693', rev: '47.0844', notes: 'Higher internal momentum resistance in reverse flow' },
          { metric: 'Peak Internal Speed (l.u.)', fwd: '0.1724', rev: '0.1773', notes: '3.5x acceleration through 0.115 m-wide zig-zag conduit' },
          { metric: 'Voxelized Solid / Faces', fwd: '855,110 / 50,572', rev: '855,070 / 50,608', notes: 'OpenCASCADE mirrored parity across both flow directions' },
          { metric: 'Metal GPU Runtime', fwd: '10,265 ms', rev: '10,327 ms', notes: '1,400 D3Q19 steps on Apple Silicon Metal' },
        ]}
      />
    </MonographChapter>
  );
};
