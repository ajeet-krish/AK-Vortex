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

export const ReentryCapsulePage: React.FC = () => {
  return (
    <MonographChapter
      chapterLabel="Chapter 01 | Space & Launch Vehicles (Compressible FVM + FSI)"
      title="Supersonic Blunt Re-entry Capsule with RCS Pods (Ma = 3.0)"
      lead="How does a blunt spherical-segment heatshield capsule with protruding RCS thruster pods behave at Mach 3.0 across ballistic (AoA = 0 deg) and lifting (AoA = 15 deg) re-entry trim? Solved with AK-Vortex's 3D HLLC + MUSCL + SSP-RK2 compressible Euler solver and exported directly to CrucibleFEA for one-way aero-structural FSI."
    >
      <StudyMetadataStrip
        cadFile="cad/reentry_capsule_a15.stl"
        caseFile="cases/3d_reentry_capsule_a15.json"
        meshSummary="144 x 68 x 68 (665,856 cells)"
        solverSummary="Compressible-FVM-3D (HLLC/MUSCL, 5,500 ms)"
      />

      <ReportSection number="1.1" title="Detached Bow Shock & Lifting Re-entry Physics">
        <MarginNote label="CrucibleFEA FSI">
          Exports 5,406 watertight surface faces (peak stagnation gauge pressure +121.5 kPa) to{' '}
          <code>fsi_surface_loads.json</code> for structural heatshield analysis.
        </MarginNote>
        <p>
          Planetary re-entry vehicles rely on a blunt spherical-segment heatshield to push a strong detached bow shock
          ahead of the nose, converting kinetic energy into thermal enthalpy in the shock layer rather than on the
          wall. Pitching the capsule to <MathFormula tex="\alpha = 15^\circ" /> breaks axial symmetry and produces
          cross-range lift modulation, while four aft RCS thruster pods generate localized oblique-shock wake
          disturbances.
        </p>
        <MathBlock
          tex="\frac{\delta}{R} = 0.143 \exp\left(\frac{3.24}{Ma_\infty^2}\right), \qquad Ma_\infty = 3.0 \implies \left(\frac{\delta}{R}\right)_{\text{Billig}} = 0.205"
          eqNumber="1.1"
          caption="Billig (1967) empirical detached bow-shock standoff correlation for spherical-segment blunt bodies."
        />
      </ReportSection>

      <WideBand>
        <CfdViewport
          url="./assets/data/cases3d/3d_reentry_capsule_a15_mesh.json"
          figureNumber="Figure 1.1"
          caption="Interactive 3D view of the Blunt Re-entry Capsule at Ma = 3.0, AoA = 15 deg: solid STL heatshield and RCS pods with surface Cp, mid-plane Mach/Cp slice, and 3D supersonic streamlines."
          defaultField="cp"
          defaultColormap="RdBu_r"
        />
      </WideBand>

      <StaticFigure
        src="./assets/images/cases3d/reentry_capsule_schlieren.png"
        alt="Numerical Schlieren bow shock comparison for AoA 0 vs 15 deg"
        figureNumber="Figure 1.2"
        caption="Side-by-side numerical Schlieren (|grad rho|) comparing ballistic trim (AoA = 0 deg) vs. lifting re-entry (AoA = 15 deg) at Ma = 3.0, annotating measured bow-shock standoff delta/R = 0.379 against Billig's spherical correlation (0.205)."
      />

      <StaticFigure
        src="./assets/images/cases3d/3d_reentry_capsule_a15_velocity.png"
        alt="Re-entry capsule Mach number and streamlines at AoA=15"
        figureNumber="Figure 1.3"
        caption="Mid-plane Mach number (inferno) showing subsonic stagnation behind the detached bow shock and supersonic expansion around the shoulder and RCS pods (peak Ma = 3.2045)."
      />

      <StaticFigure
        src="./assets/images/cases3d/reentry_capsule_comparison.png"
        alt="Re-entry capsule force and L/D comparison"
        figureNumber="Figure 1.4"
        caption="Aerodynamic drag (Cd), lift magnitude (|Cl|), and trim efficiency (|L/D|) comparison between AoA = 0 deg and AoA = 15 deg."
      />

      <ReportSection number="1.2" title="CrucibleFEA One-Way FSI Load Handoff">
        <p>
          To bridge aerodynamic loads into structural stress analysis, <code>build_publication_assets.py</code>{' '}
          packages the 5,406 surface pressure samples from the <MathFormula tex="\alpha = 15^\circ" /> solve into{' '}
          <code>output/3d_reentry_capsule_a15/fsi_surface_loads.json</code> (schema{' '}
          <code>ak-vortex-crucible-fsi-v1</code>). Evaluated at representative supersonic entry conditions (
          <MathFormula tex="p_\infty = 12.0\text{ kPa}" />, <MathFormula tex="q_\infty = 75.6\text{ kPa}" />), the
          windward heatshield sustains a peak stagnation gauge pressure of <strong>+121.50 kPa</strong> and an
          integrated axial drag load of <strong>14,026.8 N</strong>.
        </p>
      </ReportSection>

      <BooktabsTable
        tableNumber="Table 1.1"
        caption="Measured 3D compressible FVM & FSI telemetry for the Blunt Re-entry Capsule at Ma = 3.0 (144x68x68, 320 SSP-RK2 steps)."
        columns={[
          { key: 'metric', header: 'Measurement' },
          { key: 'a0', header: 'AoA = 0 deg', align: 'right', mono: true },
          { key: 'a15', header: 'AoA = 15 deg', align: 'right', mono: true },
          { key: 'notes', header: 'Engineering Interpretation' },
        ]}
        rows={[
          { metric: 'Drag Coefficient (Cd)', a0: '1.2106', a15: '1.1688', notes: 'Wave drag + base suction across heatshield & RCS pods' },
          { metric: 'Lift Coefficient (Cl)', a0: '0.0000', a15: '-0.0808', notes: 'Symmetric at 0 deg; |L/D| = 0.0691 trim authority at 15 deg' },
          { metric: 'Peak Mach (a_inf = 1.0)', a0: '3.1316', a15: '3.2045', notes: 'Prandtl-Meyer expansion around heatshield shoulder' },
          { metric: 'Voxelized Solid / Surface Faces', a0: '14,044 / 5,360', a15: '13,828 / 5,406', notes: 'Blunt spherical heatshield + 30 deg cone + 4 RCS pods' },
          { metric: 'Peak Stagnation Gauge (FSI)', a0: '--', a15: '+121.50 kPa', notes: 'Exported to CrucibleFEA (q_inf = 75.6 kPa, Fx = 14.03 kN)' },
          { metric: 'Solver Runtime', a0: '5,131 ms', a15: '5,500 ms', notes: 'Compressible-FVM-3D (HLLC/MUSCL)' },
        ]}
      />
    </MonographChapter>
  );
};
