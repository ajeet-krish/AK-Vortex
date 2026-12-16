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

export const RocketInjectorPage: React.FC = () => {
  return (
    <MonographChapter
      chapterLabel="Chapter 10 | Liquid Propulsion & Internal Flow (Metal GPU LBM + FSI)"
      title="3D Liquid Rocket Injector Manifold & Faceplate"
      lead="Uniform propellant distribution across dozens of injector orifices is critical to combustion stability in liquid rocket engines. Starting from a 4-body SolidCraft CAD assembly (manifold dome, 12-hole impingement baffle, 49-orifice faceplate, and retaining ring), we execute AK-Vortex's native internal-flow D3Q19 Metal GPU LBM solver at 256x248x248 (15.74M cells) to compare baffled vs. unbaffled manifold hydraulics and export 386,742 surface pressure loads for CrucibleFEA structural analysis."
    >
      <ReportSection number="10.1" title="Internal Manifold Hydraulics & 49-Port Uniformity">
        <MarginNote label="42.9:1 Scale Ratio">
          Resolving 49 axial orifices (Ø2.8 mm) inside a Ø120 mm plenum requires a 256x248x248 grid (dx = 0.50 mm,
          ~5.6 cells per orifice diameter) using AK-Vortex's inverted-mask STL voxelizer and Bouzidi sub-grid walls.
        </MarginNote>
        <p>
          Cold-flow water (<MathFormula tex="\rho = 998\text{ kg/m}^3" />, <MathFormula tex="Re_{\text{in}} = 60{,}000" />)
          enters through the <MathFormula tex="\varnothing 32\text{ mm}" /> dome bore (<MathFormula tex="A_{\text{in}} = 804.2\text{ mm}^2" />),
          impinges on a <MathFormula tex="5\text{ mm}" /> baffle plate with twelve <MathFormula tex="\varnothing 16\text{ mm}" />{' '}
          transfer holes (<MathFormula tex="A_{\text{baffle}} = 3.0 \times A_{\text{in}}" />), and discharges through
          49 sharp-edged orifices (<MathFormula tex="\varnothing 2.8\text{ mm}" />, <MathFormula tex="L/D = 5.0" />,{' '}
          <MathFormula tex="A_{\text{orif}} = 301.7\text{ mm}^2 = 0.375 \times A_{\text{in}}" />) into a{' '}
          <MathFormula tex="25\text{ mm}" /> downstream chamber plenum.
        </p>
        <MathBlock
          tex="C_{d,\text{eff}} = \frac{\dot{m}}{A_{\text{orif}} \sqrt{2 \rho \Delta P}}, \qquad \sigma_{\text{RMS}} = \sqrt{\frac{1}{49}\sum_{i=1}^{49}\left(\frac{\dot{m}_i - \bar{\dot{m}}}{\bar{\dot{m}}}\right)^2}"
          eqNumber="10.1"
          caption="Effective injector discharge coefficient (0.320 baffled vs. 0.292 unbaffled) and 49-port RMS flow maldistribution."
        />
        <p>
          Because the 49 orifices occupy only 2.7% of the <MathFormula tex="\varnothing 120\text{ mm}" /> plenum
          cross-section, the faceplate backpressure naturally equalizes radial flow to within 2.6%--3.0% RMS even when
          the baffle is removed. In the unbaffled configuration, the central orifice dips to 95.2% of mean flow due to
          crossflow turn losses, whereas the baffle lifts central port flow to 102.4% while reducing overall manifold
          pressure drop from 8.07 bar to 7.42 bar.
        </p>
      </ReportSection>

      <WideBand>
        <CfdViewport
          url="./assets/data/cases3d/3d_rocket_injector_baffled_mesh.json"
          figureNumber="Figure 10.1"
          caption="Interactive 3D cutaway of the Baffled Injector Fluid Domain (256x248x248 Metal GPU LBM): dome inlet, 12-hole impingement baffle, 49 orifice jets, mid-plane slice, and 24 bore-seeded streamlines."
          defaultField="speed"
          defaultColormap="turbo"
        />
      </WideBand>

      <StaticFigure
        src="./assets/images/cases3d/injector_cad_section.png"
        alt="SolidCraft section view of the 4-body liquid rocket injector assembly"
        figureNumber="Figure 10.1b"
        caption="SolidCraft CAD section view showing the manifold dome, 12-hole flow baffle, 49-orifice injector faceplate (L/D = 5.0), O-ring seal groove (R = 64.25--67.75 mm), and 12x M8 flange bolt holes."
      />

      <StaticFigure
        src="./assets/images/cases3d/injector_baffled_vs_unbaffled.png"
        alt="Mid-plane velocity magnitude and gauge pressure comparison for baffled vs unbaffled injector"
        figureNumber="Figure 10.2"
        caption="Mid-plane velocity magnitude |U| (jet, top) and gauge pressure P_gauge (RdBu_r, bottom) comparing the Baffled Baseline (left) and Unbaffled (right) manifold designs at 5,000 steps."
      />

      <StaticFigure
        src="./assets/images/cases3d/injector_baffled_vs_unbaffled_rings.png"
        alt="49-port orifice flow uniformity by radial ring"
        figureNumber="Figure 10.3"
        caption="Normalized orifice mass flow across all 49 ports grouped by radial ring (Center, Ring 1 r=20 mm, Ring 2 r=36 mm, Ring 3 r=50 mm)."
      />

      <ReportSection number="10.2" title="CrucibleFEA One-Way FSI Handoff">
        <p>
          To evaluate faceplate bending, dome hoop stress, and M8 bolt preload margin, AK-Vortex exports the wet
          internal pressure field in the exact SolidCraft CAD coordinate frame (SI meters, Z-up, gauge pressure in
          Pascals) as <code>fsi_surface_loads_baffled.json</code> (386,742 surface samples). The pressurized boundary
          extends radially past the <MathFormula tex="\varnothing 120\text{ mm}" /> plenum to the O-ring centerline at{' '}
          <MathFormula tex="R = 66\text{ mm}" />, adding 1,823.5 N of annular flange-face load on top of the 440.1 N
          net axial fluid force across the baffled assembly.
        </p>
      </ReportSection>

      <BooktabsTable
        tableNumber="Table 10.1"
        caption="Measured 256x248x248 Metal GPU D3Q19 LBM results comparing Baffled Baseline vs. Unbaffled injector manifolds (5,000 steps, cold-flow water)."
        columns={[
          { key: 'metric', header: 'Measurement' },
          { key: 'baffled', header: 'Baffled Baseline', align: 'right', mono: true },
          { key: 'unbaffled', header: 'Unbaffled', align: 'right', mono: true },
          { key: 'notes', header: 'Engineering Interpretation' },
        ]}
        rows={[
          { metric: 'Grid / Total Cells', baffled: '256x248x248 (15.74M)', unbaffled: '256x248x248 (15.74M)', notes: '~5.6 cells across each Ø2.8 mm orifice' },
          { metric: 'Inlet / Ports / Outlet m_dot', baffled: '3.714 / 3.160 / 3.357 kg/s', unbaffled: '3.534 / 3.194 / 3.257 kg/s', notes: '9.61% / 7.84% in-out transient at 5,000 steps' },
          { metric: 'Total Pressure Drop dP', baffled: '7.417 bar (741.7 kPa)', unbaffled: '8.073 bar (807.3 kPa)', notes: 'Cold-flow water (rho = 998 kg/m^3)' },
          { metric: 'Effective Discharge Coeff (Cd)', baffled: '0.320', unbaffled: '0.292', notes: 'Sharp-edged orifice entry (L/D = 5.0)' },
          { metric: '49-Port RMS Maldistribution', baffled: '2.97% (max/min 1.10)', unbaffled: '2.57% (max/min 1.10)', notes: 'High plenum-to-orifice contraction equalizes rings' },
          { metric: 'Ring Means (C / R1 / R2 / R3)', baffled: '102.4 / 98.6 / 97.9 / 101.8%', unbaffled: '95.2 / 100.1 / 99.2 / 100.7%', notes: 'Normalized to 49-port mean mass flow' },
          { metric: 'Peak Lattice Speed (Ma_lat)', baffled: '0.0828', unbaffled: '0.0840', notes: 'Well below LBM incompressible Mach limit' },
          { metric: 'FSI Surface Samples / Axial Load', baffled: '386,742 / 440.1 N', unbaffled: '309,460 / -335.8 N', notes: '+1,823.5 N on R=60..66 mm O-ring seal annulus' },
          { metric: 'Metal GPU Runtime', baffled: '236,890 ms', unbaffled: '231,846 ms', notes: 'Apple Silicon Metal D3Q19 + Smagorinsky LES' },
        ]}
      />
    </MonographChapter>
  );
};
