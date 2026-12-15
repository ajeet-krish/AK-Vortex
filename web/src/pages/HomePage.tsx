import React from 'react';
import { Link } from 'react-router-dom';
import { ArrowRight } from 'lucide-react';
import { StaticFigure } from '../components/ReportPrimitives';

const HARDWARE_CASES = [
  {
    chapter: '01',
    path: '/reentry-capsule',
    tag: 'Space / Compressible FVM + FSI',
    title: 'Supersonic Blunt Re-entry Capsule (Ma=3.0)',
    img: './assets/images/cases3d/reentry_capsule_schlieren.png',
    desc: 'Spherical-segment heatshield + 4 RCS pods at AoA = 0 vs. 15 deg (144x68x68 HLLC/MUSCL) with Billig bow-shock comparison and CrucibleFEA FSI handoff.',
    metrics: 'Cd = 1.1688 | Cl = -0.0808 | Peak +121.5 kPa FSI',
  },
  {
    chapter: '02',
    path: '/dsi-sduct',
    tag: 'Aerospace / Propulsion',
    title: 'Supersonic DSI & S-Duct Fighter Intake (Ma=1.6)',
    img: './assets/images/cases3d/dsi_sduct_aip.png',
    desc: '3D Diverterless Supersonic Inlet bump + curved S-duct diffuser comparing smooth baseline vs. 4 internal vortex generators on 160x72x72.',
    metrics: 'AIP Ma = 1.235 | -2.6% pressure spread w/ VGs',
  },
  {
    chapter: '03',
    path: '/venturi-diffuser',
    tag: 'Automotive / Motorsport',
    title: 'Formula Underbody Venturi & Straked Diffuser',
    img: './assets/images/cases3d/venturi_diffuser_comparison.png',
    desc: 'Ground-effect Venturi tunnel + 15 deg straked rear diffuser vs. baseline flat floor on a 224x88x88 Metal GPU grid (1.73M cells).',
    metrics: 'Cl = +0.6925 -> -2.5571 | -Cl/Cd = 2.458',
  },
  {
    chapter: '04',
    path: '/tesla-valve',
    tag: 'Mechanical / Fluidics',
    title: '3D Multi-Stage Tesla Valve Fluidic Diode',
    img: './assets/images/cases3d/tesla_valve_comparison.png',
    desc: '3-stage no-moving-parts fluidic diode simulated in forward vs. reverse flow on a 224x88x64 internal duct grid (752,202 matched solid cells).',
    metrics: 'Di = 1.0508 | dP_rev = 0.04614 vs dP_fwd = 0.04391',
  },
  {
    chapter: '05',
    path: '/uav-wing',
    tag: 'Aerospace / UAV',
    title: '3D Swept UAV Wing with Winglet',
    img: './assets/images/cases3d/3d_uav_wing_winglet_velocity.png',
    desc: 'Swept, tapered NACA 2412 wing at 6 deg angle of attack with a blended upturned winglet on a 224x88x96 grid (1.89M cells).',
    metrics: 'Cd = 0.7447 | Cl = +2.3978 | 11,646 ms',
  },
  {
    chapter: '06',
    path: '/rear-wing-drs',
    tag: 'Automotive / Motorsport',
    title: 'Motorsport Rear Wing & DRS Flap',
    img: './assets/images/cases3d/3d_rear_wing_drs_closed_velocity.png',
    desc: 'Dual-element inverted cambered rear wing with endplates comparing DRS Closed (28 deg flap) vs. DRS Open (4 deg flap) on 224x88x88.',
    metrics: 'Cl = -2.5445 -> -1.8929 | -25.6% downforce',
  },
  {
    chapter: '07',
    path: '/ducted-fan',
    tag: 'Turbomachinery / Propulsors',
    title: '3D Ducted Fan Shroud & Stators',
    img: './assets/images/cases3d/3d_ducted_fan_shroud_velocity.png',
    desc: 'OpenCASCADE bellmouth inlet shroud, central nosecone hub, and four radial stator struts on a 224x88x88 grid (1.73M cells).',
    metrics: 'Cd = 0.2813 | Cl = 0.0005 | 11,145 ms',
  },
  {
    chapter: '08',
    path: '/finned-actuator',
    tag: 'Robotics / Cooling',
    title: '3D Finned Robotics Actuator Housing',
    img: './assets/images/cases3d/3d_finned_actuator_velocity.png',
    desc: 'Cylindrical robot joint actuator shell with six radial aluminum cooling fins in crossflow (Re = 800, 224x88x88 grid).',
    metrics: 'Cd = 1.8313 | 13,058 faces | 10,483 ms',
  },
  {
    chapter: '09',
    path: '/grid-fin',
    tag: 'High-Mach / Compressible FVM',
    title: 'Supersonic Titanium Grid Fin (Ma=2.5)',
    img: './assets/images/cases3d/3d_titanium_grid_fin_m25_velocity.png',
    desc: 'Shared CrucibleFEA titanium lattice fin CAD at Mach 2.5 solved with 3D HLLC + MUSCL + SSP-RK2 compressible Euler (160x80x80).',
    metrics: 'Cd = 1.4564 | Cl = +0.0844 | 8,540 ms',
  },
];

const BENCHMARK_CHAPTERS = [
  {
    chapter: '10',
    path: '/benchmarks-2d',
    title: '2D Incompressible Benchmarks',
    desc: 'Ghia cavity Re=100/400 centerline overlays, Von Karman cylinder wake, Armaly step, and ISO 5167 orifice plate.',
  },
  {
    chapter: '11',
    path: '/benchmarks-3d',
    title: '3D Incompressible Benchmarks',
    desc: '3D cubic cavity, STL sphere drag, and 25 deg slant Ahmed body with interactive 3D mesh & streamline viewers.',
  },
  {
    chapter: '12',
    path: '/benchmarks-compressible',
    title: '3D Compressible & V&V Scorecard',
    desc: 'Sod shock tube exact Riemann verification, Ma=2.0 bow shock, and the Master Accuracy Scorecard.',
  },
];

export const HomePage: React.FC = () => {
  return (
    <div className="space-y-12">
      <header className="border-b border-[var(--rule-strong)] pb-8">
        <div className="font-mono text-xs uppercase tracking-widest text-[var(--accent-blueprint)] mb-3">
          Technical Monograph | Pure-Rust GPU 2D/3D CFD Solver
        </div>
        <h1 className="font-serif-body text-3xl sm:text-4xl font-semibold tracking-tight text-[var(--ink-primary)] leading-tight max-w-3xl">
          AK-Vortex 3.0: GPU-Accelerated 3D Lattice Boltzmann &amp; Compressible Euler Solvers
        </h1>
        <div className="prose-monograph mt-5 max-w-[74ch] space-y-4">
          <p>
            Before aerospace, motorsport, or robotics teams commit hardware to flight or wind-tunnel testing, they
            simulate airflow and shock waves directly from 3D CAD geometry. AK-Vortex 3.0 implements the entire CFD
            pipeline from scratch in pure Rust: watertight STL ray-cast voxelization, <code>wgpu</code> Metal GPU
            compute kernels for D3Q19 Regularized LBM with Smagorinsky LES, a 3D Finite-Volume HLLC/MUSCL compressible
            Euler solver, and interactive ParaView-style 3D mesh, slice, and streamline visualization.
          </p>
        </div>

        <div className="mt-7 grid grid-cols-2 sm:grid-cols-4 gap-3">
          {[
            { label: 'Incompressible Core', value: 'D3Q19 + Bouzidi', sub: '~10s / 1.89M cells (Metal)' },
            { label: 'Compressible Core', value: '3D HLLC + MUSCL', sub: 'SSP-RK2 Euler (Ma 2.5)' },
            { label: 'Verified Unit Tests', value: '37 Passing', sub: '2D + 3D + Shock Tube' },
            { label: '3D Hardware Studies', value: '9 Configurations', sub: 'Space, Aero, Auto, Mech' },
          ].map((stat) => (
            <div
              key={stat.label}
              className="rounded-[2px] border border-[var(--rule-hairline)] bg-[var(--bg-plate)] p-3.5"
            >
              <div className="font-mono text-[10px] uppercase tracking-wider text-[var(--ink-muted)]">
                {stat.label}
              </div>
              <div className="mt-1 font-mono text-sm font-semibold text-[var(--ink-primary)] tabular-nums">
                {stat.value}
              </div>
              <div className="mt-0.5 font-mono text-[11px] text-[var(--ink-secondary)]">{stat.sub}</div>
            </div>
          ))}
        </div>
      </header>

      <section>
        <div className="mb-5">
          <h2 className="font-serif-body text-2xl font-semibold text-[var(--ink-primary)]">
            3D Hardware Case Studies
          </h2>
          <p className="mt-1 text-sm text-[var(--ink-secondary)]">
            Each chapter starts from a watertight 3D STL model, executes on Apple Silicon Metal GPU or parallel FVM,
            and includes a full solid-mesh Three.js viewport with mid-plane slices and 3D streamlines.
          </p>
        </div>

        <div className="grid grid-cols-1 md:grid-cols-2 gap-5">
          {HARDWARE_CASES.map((item) => (
            <Link
              key={item.path}
              to={item.path}
              className="group rounded-[2px] border border-[var(--rule-hairline)] bg-[var(--bg-plate)] overflow-hidden flex flex-col transition hover:border-[var(--accent-blueprint)]"
            >
              <div className="border-b border-[var(--rule-hairline)] bg-[var(--bg-tint)]">
                <img
                  src={item.img}
                  alt={item.title}
                  loading="lazy"
                  className="w-full aspect-[16/7] object-cover block"
                />
              </div>
              <div className="p-4 flex-1 flex flex-col">
                <div className="flex items-center justify-between gap-2 mb-1.5">
                  <span className="font-mono text-[10px] uppercase tracking-wider text-[var(--accent-blueprint)]">
                    CH. {item.chapter} | {item.tag}
                  </span>
                  <ArrowRight
                    className="h-3.5 w-3.5 text-[var(--ink-muted)] group-hover:text-[var(--accent-blueprint)] transition"
                    strokeWidth={1.5}
                  />
                </div>
                <h3 className="font-serif-body text-lg font-semibold text-[var(--ink-primary)] group-hover:text-[var(--accent-blueprint)] transition">
                  {item.title}
                </h3>
                <p className="mt-1.5 text-xs text-[var(--ink-secondary)] leading-relaxed flex-1">
                  {item.desc}
                </p>
                <div className="mt-3 pt-2.5 border-t border-[var(--rule-hairline)] font-mono text-[11px] text-[var(--ink-primary)] tabular-nums">
                  {item.metrics}
                </div>
              </div>
            </Link>
          ))}
        </div>
      </section>

      <section>
        <h2 className="font-serif-body text-2xl font-semibold text-[var(--ink-primary)] mb-2">
          Verification &amp; Benchmark Chapters
        </h2>
        <p className="text-sm text-[var(--ink-secondary)] mb-4">
          Inspect every 2D, 3D incompressible, and 3D compressible benchmark with analytical overlays.
        </p>
        <div className="grid grid-cols-1 md:grid-cols-3 gap-4 mb-6">
          {BENCHMARK_CHAPTERS.map((b) => (
            <Link
              key={b.path}
              to={b.path}
              className="group rounded-[2px] border border-[var(--rule-hairline)] bg-[var(--bg-plate)] p-4 transition hover:border-[var(--accent-blueprint)]"
            >
              <div className="font-mono text-[10px] uppercase tracking-wider text-[var(--accent-blueprint)]">
                CH. {b.chapter}
              </div>
              <div className="mt-1 font-serif-body text-base font-semibold text-[var(--ink-primary)] group-hover:text-[var(--accent-blueprint)]">
                {b.title}
              </div>
              <p className="mt-1.5 text-xs text-[var(--ink-secondary)] leading-relaxed">{b.desc}</p>
            </Link>
          ))}
        </div>
        <StaticFigure
          src="./assets/images/vv_master_scorecard.png"
          alt="AK-Vortex 3.0 Master V&V Accuracy Scorecard"
          figureNumber="FIG 0.1"
          caption="Master V&V Accuracy Scorecard across Tier 1 (2D) and Tier 2 (3D Metal GPU) benchmarks."
        />
      </section>
    </div>
  );
};
