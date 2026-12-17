import React, { useState } from 'react';
import { ArrowUpRight } from 'lucide-react';
import {
  BooktabsTable,
  MarginNote,
  MonographChapter,
  ReportSection,
  StaticFigure,
  WideBand,
} from '../components/ReportPrimitives';

interface VariantSpec {
  id: 'v1' | 'v2' | 'v3' | 'v4';
  code: string;
  label: string;
  config: string;
  img: string;
  downforceN: string;
  dragN: string;
  ld: string;
  clCd: string;
  tipMm: string;
  twistDeg: string;
  pylonMpa: string;
  sf: string;
  dfPerKg: string;
  takeaway: string;
}

const VARIANTS: VariantSpec[] = [
  {
    id: 'v1',
    code: 'V1',
    label: 'V1: Swept Baseline',
    config: '260/230 mm chord, 35 mm sweep, 8 deg AoA, 680 mm pylons, 0 mm Gurney',
    img: './assets/gt_wing_fsi/gt_wing_split_hero_v1.png',
    downforceN: '269.4 N',
    dragN: '85.5 N',
    ld: '3.15',
    clCd: '0.406 / 0.129',
    tipMm: '0.60 mm',
    twistDeg: '-0.10 deg',
    pylonMpa: '5.86 MPa',
    sf: '47.1',
    dfPerKg: '18.51 N/kg',
    takeaway:
      'Balanced GT reference: planform taper and 35 mm sweep trim 0.88 kg of wing mass relative to V2 while keeping L/D at 3.15 and wingtip deflection at 0.60 mm.',
  },
  {
    id: 'v2',
    code: 'V2',
    label: 'V2: Straight Track',
    config: '260/260 mm constant chord, 0 mm sweep, 8 deg AoA, 680 mm pylons, 0 mm Gurney',
    img: './assets/gt_wing_fsi/gt_wing_split_hero_v2.png',
    downforceN: '271.9 N',
    dragN: '85.2 N',
    ld: '3.19',
    clCd: '0.394 / 0.124',
    tipMm: '0.61 mm',
    twistDeg: '-0.11 deg',
    pylonMpa: '6.45 MPa',
    sf: '42.8',
    dfPerKg: '17.62 N/kg',
    takeaway:
      'Constant-chord planform adds +4.0% area (0.364 vs. 0.350 m^2) and +2.5 N downforce, but adds +0.88 kg outboard mass, dropping downforce-to-mass to 17.62 N/kg.',
  },
  {
    id: 'v3',
    code: 'V3',
    label: 'V3: Wide Stance',
    config: '260/230 mm chord, 35 mm sweep, 8 deg AoA, 980 mm pylons, 0 mm Gurney',
    img: './assets/gt_wing_fsi/gt_wing_split_hero_v3.png',
    downforceN: '267.7 N',
    dragN: '83.7 N',
    ld: '3.20',
    clCd: '0.404 / 0.126',
    tipMm: '0.38 mm',
    twistDeg: '-0.08 deg',
    pylonMpa: '4.88 MPa',
    sf: '56.5',
    dfPerKg: '18.37 N/kg',
    takeaway:
      'Best overall efficiency (L/D = 3.20) and structural stiffness: moving pylons outboard to 980 mm cuts wingtip deflection by 36% and pylon stress by 17%.',
  },
  {
    id: 'v4',
    code: 'V4',
    label: 'V4: High-Load Gurney',
    config: '260/230 mm chord, 35 mm sweep, 12 deg AoA, 680 mm pylons, 12 mm Gurney',
    img: './assets/gt_wing_fsi/gt_wing_split_hero_v4.png',
    downforceN: '340.4 N',
    dragN: '110.2 N',
    ld: '3.09',
    clCd: '0.514 / 0.166',
    tipMm: '0.62 mm',
    twistDeg: '-0.10 deg',
    pylonMpa: '6.91 MPa',
    sf: '40.0',
    dfPerKg: '23.32 N/kg',
    takeaway:
      'Peak grip envelope: +26.4% downforce (340.4 N) and 23.32 N/kg downforce-to-mass with only a 1.9% L/D penalty, while tip deflection remains 0.62 mm.',
  },
];

export const GtWingFsiPage: React.FC = () => {
  const [selectedId, setSelectedId] = useState<VariantSpec['id']>('v4');
  const active = VARIANTS.find((v) => v.id === selectedId) ?? VARIANTS[0];

  return (
    <MonographChapter
      chapterLabel="Chapter 11 | Coupled Multiphysics (One-Way FSI)"
      title="GT Swan-Neck Rear Wing: 4-Variant Aero-Structural Trade Study"
      lead="How do planform taper, pylon stance, angle of attack, and a trailing-edge Gurney flap trade downforce against drag and structural bending at 200 km/h? This study couples AK-Vortex 3D LBM-LES directly to Crucible-FEA Tet10 across four controlled GT rear-wing geometries."
    >
      <ReportSection number="11.1" title="Spoilers vs. Inverted Rear Wings & Why Swan-Neck Mounts Matter">
        <MarginNote label="Aero vs. Mass">
          At 200 km/h (55.6 m/s), dynamic pressure is 1,893.5 Pa. A 14.6 kg wing generating 340.4 N of downforce delivers 23.3 N of tire grip per kilogram of hardware.
        </MarginNote>
        <p>
          In everyday automotive design, a <strong>rear spoiler</strong> is a small lip or decklid extension whose job is to
          &quot;spoil&quot; unfavorable airflow over a fastback trunk: it trips the boundary layer, reduces rear-axle lift,
          and often lowers overall pressure drag. By contrast, a <strong>motorsport rear wing</strong> is a true inverted
          airfoil suspended in clean freestream air above the rear deck. Instead of merely reducing lift, it actively
          accelerates air underneath its curved lower suction surface to generate strong negative lift (downforce), pressing
          the rear tires into the tarmac during high-speed cornering without adding vehicle mass or inertial penalty.
        </p>
        <p>
          Conventional bottom-mounted uprights bolt directly to that high-speed lower suction surface, creating local
          stagnation bubbles, horseshoe vortices, and premature separation right where suction peaks. A{' '}
          <strong>swan-neck pylon</strong> wraps over the leading edge and bolts into a clevis on the low-sensitivity{' '}
          <em>upper</em> pressure surface instead, leaving the entire lower suction surface completely unobstructed.
        </p>
      </ReportSection>

      <ReportSection number="11.2" title="Interactive V1-V4 Coupled FSI Explorer">
        <p>
          All four variants share a 1,400 mm span, trunk mounting datum at Z = 0, and identical half-span simulation
          conditions (Y &gt;= 0 symmetry on an 8.92M-voxel D3Q19 LBM-LES grid at dx = 6.25 mm on Apple M5 Metal GPU,
          coupled to ~27k-node quadratic Tet10 meshes in Crucible-FEA). Select a variant below to inspect its coupled
          split-view render and structural response.
        </p>

        <WideBand>
          <div className="rounded-[2px] border border-[var(--rule-hairline)] bg-[var(--bg-plate)] p-4 space-y-4">
            <div className="flex flex-wrap items-center justify-between gap-2 border-b border-[var(--rule-hairline)] pb-3">
              <div className="flex flex-wrap gap-2">
                {VARIANTS.map((v) => {
                  const isActive = v.id === active.id;
                  return (
                    <button
                      key={v.id}
                      type="button"
                      onClick={() => setSelectedId(v.id)}
                      className={`rounded-[2px] border px-3 py-1.5 font-mono text-xs font-medium transition ${
                        isActive
                          ? 'border-[var(--accent-blueprint)] bg-[var(--accent-blueprint)] text-white'
                          : 'border-[var(--rule-hairline)] bg-[var(--bg-canvas)] text-[var(--ink-primary)] hover:border-[var(--ink-primary)]'
                      }`}
                    >
                      {v.label}
                    </button>
                  );
                })}
              </div>
              <span className="font-mono text-[11px] text-[var(--ink-muted)]">{active.config}</span>
            </div>

            <div className="grid grid-cols-2 gap-3 sm:grid-cols-4">
              <div className="rounded-[2px] border border-[var(--rule-hairline)] bg-[var(--bg-canvas)] p-3">
                <div className="font-mono text-[10px] uppercase tracking-wider text-[var(--ink-muted)]">
                  Full-Wing Downforce
                </div>
                <div className="mt-1 font-mono text-lg font-semibold text-[var(--ink-primary)]">
                  {active.downforceN}
                </div>
                <div className="font-mono text-[11px] text-[var(--ink-secondary)]">Drag: {active.dragN}</div>
              </div>
              <div className="rounded-[2px] border border-[var(--rule-hairline)] bg-[var(--bg-canvas)] p-3">
                <div className="font-mono text-[10px] uppercase tracking-wider text-[var(--ink-muted)]">
                  Efficiency (L/D)
                </div>
                <div className="mt-1 font-mono text-lg font-semibold text-[var(--ink-primary)]">{active.ld}</div>
                <div className="font-mono text-[11px] text-[var(--ink-secondary)]">CL/CD: {active.clCd}</div>
              </div>
              <div className="rounded-[2px] border border-[var(--rule-hairline)] bg-[var(--bg-canvas)] p-3">
                <div className="font-mono text-[10px] uppercase tracking-wider text-[var(--ink-muted)]">
                  Wingtip Bending
                </div>
                <div className="mt-1 font-mono text-lg font-semibold text-[var(--ink-primary)]">{active.tipMm}</div>
                <div className="font-mono text-[11px] text-[var(--ink-secondary)]">Twist: {active.twistDeg}</div>
              </div>
              <div className="rounded-[2px] border border-[var(--rule-hairline)] bg-[var(--bg-canvas)] p-3">
                <div className="font-mono text-[10px] uppercase tracking-wider text-[var(--ink-muted)]">
                  6061-T6 Pylon Stress
                </div>
                <div className="mt-1 font-mono text-lg font-semibold text-[var(--ink-primary)]">{active.pylonMpa}</div>
                <div className="font-mono text-[11px] text-[var(--ink-secondary)]">
                  SF: {active.sf} | {active.dfPerKg}
                </div>
              </div>
            </div>

            <div className="overflow-hidden rounded-[2px] border border-[var(--rule-hairline)] bg-[#0f172a]">
              <img
                src={active.img}
                alt={`${active.label} coupled CFD and FEA split-view`}
                className="w-full h-auto block"
              />
            </div>

            <p className="font-sans-ui text-xs leading-relaxed text-[var(--ink-secondary)]">
              <strong className="text-[var(--ink-primary)]">{active.code} Engineering Takeaway:</strong>{' '}
              {active.takeaway}
            </p>
          </div>
        </WideBand>
      </ReportSection>

      <ReportSection number="11.3" title="Flow-Field Physics & Quantitative V1-V4 Comparison">
        <p>
          Midspan (Y = 0) and pylon-station (Y = pylon_spacing / 2) velocity slices confirm clean, attached suction-side
          flow across V1, V2, and V3. In V4, raising angle of attack to 12 deg and adding the 12 mm Gurney flap produces a
          stronger suction peak underneath the airfoil and a clean counter-rotating recirculation bubble behind the
          trailing-edge lip, lifting full-wing downforce by +26.4% (340.4 N) at the cost of +28.9% drag (110.2 N).
        </p>

        <StaticFigure
          src="./assets/gt_wing_fsi/gt_wing_slices_midspan_pylon.png"
          alt="Midspan and pylon-station velocity magnitude slices across V1-V4"
          figureNumber="Figure 11.1"
          caption="Midspan (Y = 0) and pylon-station normalized velocity |V|/U_inf (jet colormap) with overlaid 2D streamlines, illustrating unobstructed lower suction flow and V4 Gurney wake separation."
        />

        <StaticFigure
          src="./assets/gt_wing_fsi/gt_wing_v4_turntable.gif"
          alt="V4 High-Load Gurney 3D surface Cp and wake streamline turntable"
          figureNumber="Figure 11.2"
          caption="360-degree 3D turntable of V4 High-Load Gurney showing surface pressure coefficient Cp (RdBu_r) and 3D trailing-edge/wingtip wake streamlines."
        />

        <StaticFigure
          src="./assets/gt_wing_fsi/gt_wing_master_comparison.png"
          alt="Master 6-panel V1-V4 FSI comparison"
          figureNumber="Figure 11.3"
          caption="6-panel comparative summary across V1-V4: aerodynamic loads, L/D efficiency, wingtip vs. midspan deflection, 6061-T6 pylon stress & safety factor, downforce-to-mass ratio, and V1 coarse-vs-fine mesh sensitivity."
        />

        <BooktabsTable
          tableNumber="Table 11.1"
          caption="Master full-wing aerodynamic and structural comparison at 200 km/h (U_inf = 55.6 m/s, q_inf = 1,893.5 Pa)."
          columns={[
            { key: 'variant', header: 'Variant' },
            { key: 'sref', header: 'S_ref (m^2)', align: 'right', mono: true },
            { key: 'df', header: 'Downforce (N)', align: 'right', mono: true },
            { key: 'drag', header: 'Drag (N)', align: 'right', mono: true },
            { key: 'ld', header: 'L/D', align: 'right', mono: true },
            { key: 'tip', header: 'Tip Defl. (mm)', align: 'right', mono: true },
            { key: 'stress', header: 'Pylon (MPa)', align: 'right', mono: true },
            { key: 'ratio', header: 'N / kg', align: 'right', mono: true },
          ]}
          rows={[
            {
              variant: 'V1 Swept Baseline',
              sref: '0.350',
              df: '269.4',
              drag: '85.5',
              ld: '3.15',
              tip: '0.60',
              stress: '5.86 (SF 47.1)',
              ratio: '18.51',
            },
            {
              variant: 'V2 Straight Track',
              sref: '0.364',
              df: '271.9',
              drag: '85.2',
              ld: '3.19',
              tip: '0.61',
              stress: '6.45 (SF 42.8)',
              ratio: '17.62',
            },
            {
              variant: 'V3 Wide Stance',
              sref: '0.350',
              df: '267.7',
              drag: '83.7',
              ld: '3.20',
              tip: '0.38',
              stress: '4.88 (SF 56.5)',
              ratio: '18.37',
            },
            {
              variant: 'V4 High-Load Gurney',
              sref: '0.350',
              df: '340.4',
              drag: '110.2',
              ld: '3.09',
              tip: '0.62',
              stress: '6.91 (SF 40.0)',
              ratio: '23.32',
            },
          ]}
        />
      </ReportSection>

      <ReportSection number="11.4" title="One-Way FSI Coupling & Real-World Design Implications">
        <MarginNote label="FSI Validity Gate">
          Peak wingtip deflection stays under 0.62 mm (&lt; 0.1% of 700 mm half-span) and twist stays under 0.11 deg (&lt; 0.5 deg), validating one-way coupling.
        </MarginNote>
        <p>
          Surface pressure coefficients from AK-Vortex were scaled to 200 km/h track loads (p = Cp * q_inf) and
          conservatively mapped onto Crucible-FEA exterior Tet10 faces via normal-aligned inverse-distance weighting.
          Raw downforce conservation error stays between 1.53% (V4) and 2.31% (V2), while raw drag discrepancy
          (8.74%--12.78%) reflects Cartesian LBM stair-stepped voxel normals relative to smooth curved Tet10 faces.
        </p>
        <ul className="list-disc pl-5 space-y-2 text-[var(--ink-secondary)]">
          <li>
            <strong>Circuit-specific aero selection:</strong> V3 Wide Stance (L/D = 3.20, lowest drag at 83.7 N) is ideal
            for low-drag endurance tracks (Monza, Le Mans), whereas V4 High-Load Gurney (+26.4% downforce, 23.32 N/kg)
            suits high-downforce circuits and Time Attack sprints.
          </li>
          <li>
            <strong>Outboard pylon spacing pays twice:</strong> Moving pylons from 680 mm (V1) to 980 mm (V3) cuts the
            wingtip cantilever by 150 mm, reducing tip deflection by 36% and pylon bending stress by 17% with zero mass
            penalty.
          </li>
          <li>
            <strong>Mass vs. area in planform taper:</strong> V2&apos;s constant 260 mm chord only adds +2.5 N of
            downforce over V1 while adding +0.88 kg of outboard mass, confirming that tapered, mildly swept tips (V1)
            improve downforce-to-mass efficiency.
          </li>
          <li>
            <strong>Structural headroom:</strong> Even with solid-section CFRP stiffness (a stiff upper-bound baseline
            compared to hollow foam-core prepreg skins), 6061-T6 pylon safety factors exceed 40x under 200 km/h steady
            loads, showing significant mass-reduction margin via thinner wall pockets or narrower pylon plate thickness.
          </li>
        </ul>

        <div className="mt-4 flex flex-col sm:flex-row sm:items-center justify-between gap-3 rounded-[2px] border border-[var(--accent-blueprint)]/40 bg-[var(--bg-plate)] p-4">
          <div>
            <div className="font-mono text-[11px] uppercase tracking-wider text-[var(--accent-blueprint)]">
              Companion Structural Chapter
            </div>
            <div className="mt-0.5 font-serif-body text-sm font-semibold text-[var(--ink-primary)]">
              CrucibleFEA: Swan-Neck Arch Stress, Truss Load Paths &amp; Tet10 Mesh Sensitivity
            </div>
          </div>
          <a
            href="https://ajeet-krish.github.io/Crucible-FEA/#/gt-wing-fsi"
            target="_blank"
            rel="noreferrer"
            className="inline-flex shrink-0 items-center gap-1.5 rounded-[2px] border border-[var(--accent-blueprint)] bg-[var(--accent-blueprint)] px-3 py-1.5 font-sans-ui text-xs font-medium text-white transition hover:opacity-90"
          >
            <span>Read Structural Study</span>
            <ArrowUpRight className="h-3.5 w-3.5" />
          </a>
        </div>
      </ReportSection>
    </MonographChapter>
  );
};
