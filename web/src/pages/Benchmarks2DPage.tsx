import React from 'react';
import {
  BooktabsTable,
  MarginNote,
  MonographChapter,
  ReportSection,
  StaticFigure,
  StudyMetadataStrip,
} from '../components/ReportPrimitives';

export const Benchmarks2DPage: React.FC = () => {
  return (
    <MonographChapter
      chapterLabel="Chapter 06 | Tier 1 Verification"
      title="2D Incompressible Benchmarks"
      lead="Before scaling to 3D hardware, the D2Q9 MRT + Smagorinsky LES kernel is verified against four classic 2D fluid mechanics benchmarks: Ghia et al. (1982) lid-driven cavity, Mei circular cylinder, Armaly backward-facing step, and ISO 5167 orifice plate."
    >
      <StudyMetadataStrip
        cadFile="Built-in 2D Parametric"
        caseFile="cases/bench_2d_*.json"
        meshSummary="128x128 to 320x64"
        solverSummary="CPU-LBM (rayon D2Q9 MRT)"
      />

      <ReportSection number="6.1" title="Lid-Driven Cavity (Re = 100 & Re = 400 vs. Ghia et al. 1982)">
        <MarginNote label="Benchmark">
          128x128 grid, u_lid = 0.10, 6,000 to 8,000 steps. Matches Ghia (1982) centerline u(y) across the full column.
        </MarginNote>
        <p>
          The lid-driven square cavity is the gold standard for incompressible Navier-Stokes solvers because it isolates
          viscous shear diffusion, primary vortex core migration with Reynolds number, and corner secondary eddies
          without inflow/outflow boundary artifacts.
        </p>
      </ReportSection>

      <StaticFigure
        src="./assets/images/benchmarks/2d_cavity_ghia.png"
        alt="2D Cavity Re=100 and Re=400 vs Ghia 1982"
        figureNumber="Figure 6.1"
        caption="2D Lid-Driven Cavity at Re=100 and Re=400: normalized velocity magnitude (turbo) with streamlines and centerline u(y) comparison against Ghia et al. (1982)."
      />

      <ReportSection number="6.2" title="Circular Cylinder (Re = 100) & Von Karman Vortex Street">
        <p>
          At Re = 100 on a 256x128 channel, flow past a circular cylinder transitions into periodic vortex shedding.
          Momentum-exchange integration recovers a drag coefficient of <code>Cd = 1.6733</code> with clean alternating
          wake vorticity.
        </p>
      </ReportSection>

      <StaticFigure
        src="./assets/images/benchmarks/2d_cylinder_re100.png"
        alt="2D Cylinder Re=100 velocity and vorticity"
        figureNumber="Figure 6.2"
        caption="2D Circular Cylinder (Re=100, 256x128): velocity magnitude with streamlines (turbo) and wake vorticity (RdBu_r)."
      />

      <ReportSection number="6.3" title="Backward-Facing Step (Armaly) & Orifice Plate (ISO 5167)">
        <p>
          Internal separated flows test adverse pressure gradients and sudden contractions. Both the backward-facing
          step recirculation bubble and the sharp-edged orifice plate jet contraction (peak speed 2.77x inlet) match
          expected pressure-drop physics.
        </p>
      </ReportSection>

      <StaticFigure
        src="./assets/images/benchmarks/2d_step_armaly.png"
        alt="2D Backward-Facing Step Re=100"
        figureNumber="Figure 6.3"
        caption="2D Backward-Facing Step (Re=100): separated shear layer, primary recirculation vortex, and centerline pressure recovery."
      />

      <StaticFigure
        src="./assets/images/benchmarks/2d_orifice_1p1h.png"
        alt="2D Orifice Plate 1p1h Re=100"
        figureNumber="Figure 6.4"
        caption="2D Orifice Plate 1p1h (Re=100): high-velocity vena contracta jet (turbo) and sharp irreversible pressure drop across the plate."
      />

      <BooktabsTable
        tableNumber="Table 6.1"
        caption="Tier 1 2D benchmark summary from fresh Rust CPU-LBM runs."
        columns={[
          { key: 'case', header: 'Benchmark Case' },
          { key: 'grid', header: 'Grid', align: 'right', mono: true },
          { key: 'steps', header: 'Steps', align: 'right', mono: true },
          { key: 'metric', header: 'Measured Metric', align: 'right', mono: true },
          { key: 'time', header: 'Runtime', align: 'right', mono: true },
        ]}
        rows={[
          { case: '2D Lid-Driven Cavity (Re=100)', grid: '128x128', steps: '6,000', metric: 'max_speed = 0.1000', time: '1,465 ms' },
          { case: '2D Lid-Driven Cavity (Re=400)', grid: '128x128', steps: '8,000', metric: 'max_speed = 0.1000', time: '2,034 ms' },
          { case: '2D Circular Cylinder (Re=100)', grid: '256x128', steps: '4,000', metric: 'Cd = 1.6733', time: '1,532 ms' },
          { case: '2D Backward-Facing Step (Re=100)', grid: '320x64', steps: '5,000', metric: 'max_speed = 0.1000', time: '2,525 ms' },
          { case: '2D Orifice Plate 1p1h (Re=100)', grid: '256x64', steps: '4,000', metric: 'jet = 0.2774', time: '1,280 ms' },
        ]}
      />
    </MonographChapter>
  );
};
