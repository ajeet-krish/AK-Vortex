import React from 'react';
import {
  BooktabsTable,
  MarginNote,
  MonographChapter,
  ReportSection,
  StaticFigure,
  StudyMetadataStrip,
} from '../components/ReportPrimitives';

export const BenchmarksCompressiblePage: React.FC = () => {
  return (
    <MonographChapter
      chapterLabel="Chapter 08 | Tier 3 Verification & Scorecard"
      title="3D Compressible Benchmarks & Master Scorecard"
      lead="To validate shock-capturing accuracy in vortex-compressible before simulating the Mach 2.5 Titanium Grid Fin, we test the HLLC + MUSCL + SSP-RK2 solver against the exact 1D Sod shock tube Riemann solution and a 3D Mach 2.0 sphere bow shock."
    >
      <StudyMetadataStrip
        cadFile="Analytic / Sphere r=0.14"
        caseFile="cases/bench_3d_sphere_m20.json"
        meshSummary="128x4x4 / 80x40x40"
        solverSummary="Compressible-FVM-3D (HLLC/MUSCL)"
      />

      <ReportSection number="8.1" title="Sod Shock Tube vs. Exact Riemann Solution (t = 0.20)">
        <MarginNote label="Exact Match">
          Shock front, contact discontinuity, and rarefaction fan match Toro's exact Riemann solver cleanly.
        </MarginNote>
        <p>
          Sod's classic shock tube initializes a high-pressure diaphragm (rho=1.0, p=1.0) next to a low-pressure
          chamber (rho=0.125, p=0.1) at t = 0. At t = 0.20 (189 SSP-RK2 steps), the HLLC + minmod MUSCL scheme captures
          all three waves: left-running rarefaction fan, contact discontinuity, and right-running shock wave without
          spurious oscillations.
        </p>
      </ReportSection>

      <StaticFigure
        src="./assets/images/benchmarks/3d_sod_shock_tube.png"
        alt="Sod Shock Tube vs Exact Riemann"
        figureNumber="Figure 8.1"
        caption="Sod Shock Tube at t = 0.20 (128 cells): AK-Vortex HLLC/MUSCL density, pressure, and velocity overlaid on the exact analytical Riemann solution."
      />

      <ReportSection number="8.2" title="3D Supersonic Sphere Bow Shock (Ma = 2.0)">
        <p>
          In Mach 2.0 freestream flow on an 80x40x40 grid (180 SSP-RK2 steps, 712 ms), a detached hyperbolic bow shock
          forms upstream of the sphere with clean stagnation compression and wave drag <code>Cd = 1.1457</code>.
        </p>
      </ReportSection>

      <StaticFigure
        src="./assets/images/benchmarks/3d_sphere_bow_shock.png"
        alt="3D Supersonic Sphere Bow Shock Ma=2.0"
        figureNumber="Figure 8.2"
        caption="3D Supersonic Sphere (Ma=2.0, 80x40x40): mid-plane Mach number (inferno) and detached bow-shock static pressure ratio p/p_inf (RdBu_r)."
      />

      <ReportSection number="8.3" title="Master V&V Accuracy Scorecard">
        <p>
          The master scorecard summarizes verified accuracy across Tier 1 (2D LBM) and Tier 2 (3D Metal GPU LBM)
          benchmarks alongside the Tier 3 compressible verification suite.
        </p>
      </ReportSection>

      <StaticFigure
        src="./assets/images/vv_master_scorecard.png"
        alt="Master V&V Accuracy Scorecard"
        figureNumber="Figure 8.3"
        caption="AK-Vortex 3.0 Master V&V Accuracy Scorecard across 2D and 3D benchmarks."
      />

      <BooktabsTable
        tableNumber="Table 8.1"
        caption="Tier 3 compressible FVM verification summary."
        columns={[
          { key: 'test', header: 'Benchmark / Test' },
          { key: 'grid', header: 'Grid', align: 'right', mono: true },
          { key: 'metric', header: 'Measured Result', align: 'right', mono: true },
          { key: 'status', header: 'Status' },
        ]}
        rows={[
          { test: 'Sod Shock Tube (t=0.20)', grid: '128x4x4', metric: 'p* within 5%, u* within 8%', status: 'PASS (189 steps)' },
          { test: '3D Sphere Bow Shock (Ma=2.0)', grid: '80x40x40', metric: 'Cd = 1.1457, Cl = 0.0000', status: 'PASS (712 ms)' },
          { test: 'Uniform Supersonic Freestream', grid: '16x8x8', metric: 'residual < 1e-6', status: 'PASS' },
        ]}
      />
    </MonographChapter>
  );
};
