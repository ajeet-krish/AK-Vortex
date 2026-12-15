import React from 'react';
import { Link } from 'react-router-dom';
import { ArrowRight } from 'lucide-react';
import { FigurePlate } from '../components/FigurePlate';

const HARDWARE_CASES = [
  {
    chapter: '01',
    path: '/uav-wing',
    tag: 'Aerospace / UAV',
    title: '3D Swept UAV Wing with Winglet',
    img: './assets/images/cases3d/3d_uav_wing_winglet_analysis.png',
    desc: 'Swept, tapered NACA 2412 wing at 6 deg angle of attack with a blended upturned winglet on a 120x48x56 grid (Re = 1,000).',
    metrics: 'Cd = 0.6816 | Cl = +0.6957 | 1,840 ms',
  },
  {
    chapter: '02',
    path: '/rear-wing-drs',
    tag: 'Automotive / Motorsport',
    title: 'Motorsport Rear Wing & DRS Flap',
    img: './assets/images/cases3d/3d_rear_wing_drs_closed_analysis.png',
    desc: 'Dual-element inverted cambered rear wing with endplates comparing DRS Closed (28 deg flap) vs. DRS Open (4 deg flap).',
    metrics: 'Cl = -0.7384 -> -0.2531 | -65.7% downforce',
  },
  {
    chapter: '03',
    path: '/ducted-fan',
    tag: 'Turbomachinery / Propulsors',
    title: '3D Ducted Fan Shroud & Stators',
    img: './assets/images/cases3d/3d_ducted_fan_shroud_analysis.png',
    desc: 'Axisymmetric bellmouth inlet shroud, central nosecone hub, and four radial stator struts on a 120x48x48 grid (Re = 1,000).',
    metrics: 'Cd = 1.0133 | Cl = 0.0000 | 1,549 ms',
  },
  {
    chapter: '04',
    path: '/finned-actuator',
    tag: 'Robotics / Cooling',
    title: '3D Finned Robotics Actuator Housing',
    img: './assets/images/cases3d/3d_finned_actuator_analysis.png',
    desc: 'Cylindrical robot joint actuator shell with six radial aluminum cooling fins in crossflow (Re = 800, 120x48x48 grid).',
    metrics: 'Cd = 1.8079 | 4,500 faces | 1,560 ms',
  },
  {
    chapter: '05',
    path: '/grid-fin',
    tag: 'High-Mach / Compressible FVM',
    title: 'Supersonic Titanium Grid Fin (Ma=2.5)',
    img: './assets/images/cases3d/3d_titanium_grid_fin_m25_analysis.png',
    desc: '9-cell aerospace titanium lattice fin at Mach 2.5 solved with 3D HLLC + MUSCL + SSP-RK2 compressible Euler.',
    metrics: 'Cd = 1.4039 | p_max/p_inf = 8.310 | 950 ms',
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
            simulate airflow and shock waves directly from 3D CAD geometry. Commercial black-box solvers hide the
            underlying numerical methods behind opaque GUIs. AK-Vortex 3.0 implements the entire CFD pipeline from
            scratch in pure Rust: watertight STL ray-cast voxelization, <code>wgpu</code> Metal GPU compute kernels for
            D3Q19 Regularized LBM with Smagorinsky LES, a 3D Finite-Volume HLLC/MUSCL compressible Euler solver, and
            automated 3D surface pressure (<span className="font-mono">Cp</span>) extraction.
          </p>
        </div>

        <div className="mt-7 grid grid-cols-2 sm:grid-cols-4 gap-3">
          {[
            { label: 'Incompressible Core', value: 'D3Q19 Metal GPU', sub: '~1.5s / 1,000 steps' },
            { label: 'Compressible Core', value: '3D HLLC + MUSCL', sub: 'SSP-RK2 Euler (Ma 2.5)' },
            { label: 'Verified Unit Tests', value: '37 Passing', sub: '2D + 3D + Shock Tube' },
            { label: '3D Hardware Studies', value: '5 Configurations', sub: 'Aero, Auto, Prop, Space' },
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
              <div className="mt-0.5 font-mono text-[11px] text-[var(--ink-secondary)]">
                {stat.sub}
              </div>
            </div>
          ))}
        </div>
      </header>

      <section>
        <div className="flex items-baseline justify-between gap-4 mb-5">
          <div>
            <h2 className="font-serif-body text-2xl font-semibold text-[var(--ink-primary)]">
              3D Hardware Case Studies
            </h2>
            <p className="mt-1 text-sm text-[var(--ink-secondary)]">
              Each chapter starts from a watertight 3D STL model, executes on Apple Silicon Metal GPU or parallel FVM,
              and includes an interactive Three.js 3D surface pressure viewer.
            </p>
          </div>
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
        <div className="flex flex-wrap items-baseline justify-between gap-4 mb-3">
          <h2 className="font-serif-body text-2xl font-semibold text-[var(--ink-primary)]">
            Master Verification &amp; Validation Scorecard
          </h2>
          <Link
            to="/verification"
            className="font-mono text-xs text-[var(--accent-blueprint)] hover:underline inline-flex items-center gap-1"
          >
            <span>Open Chapter 06: Full V&amp;V Suite</span>
            <ArrowRight className="h-3 w-3" strokeWidth={1.5} />
          </Link>
        </div>
        <div className="prose-monograph max-w-[74ch]">
          <p>
            Every solver kernel is verified against textbook and experimental benchmarks across Tier 1 (2D Ghia cavity,
            Mei cylinder, Armaly backward-facing step), Tier 2 (3D cubic cavity, 3D sphere drag, 3D Ahmed body), and
            Tier 3 (Sod shock tube, 3D supersonic bow shock).
          </p>
        </div>
        <FigurePlate
          src="./assets/images/vv_master_scorecard.png"
          alt="AK-Vortex 3.0 Master V&V Accuracy Scorecard"
          figureNumber="FIG 0.1"
          caption="Master V&V Accuracy Scorecard across Tier 1 (2D) and Tier 2 (3D Metal GPU) benchmarks."
        />
      </section>

      <section className="rounded-[2px] border border-[var(--rule-hairline)] bg-[var(--bg-plate)] p-5">
        <div className="font-mono text-[10px] uppercase tracking-widest text-[var(--accent-blueprint)] mb-1">
          Phase 5 Roadmap | Multiphysics Bridge
        </div>
        <h2 className="font-serif-body text-xl font-semibold text-[var(--ink-primary)]">
          Coupled CFD + FEA with CrucibleFEA
        </h2>
        <div className="prose-monograph mt-2 max-w-[74ch]">
          <p>
            AK-Vortex exports watertight 3D surface pressure distributions (<span className="font-mono">surface_cp.json</span> /{' '}
            <span className="font-mono">.vtk</span>) in SI coordinates so aerodynamic loads on shared CAD hardware,
            such as the Supersonic Titanium Grid Fin or 3D UAV Wing, can be mapped directly onto{' '}
            <a
              href="https://github.com/ajeet-krish/Crucible-FEA"
              target="_blank"
              rel="noreferrer"
              className="text-[var(--accent-blueprint)] hover:underline"
            >
              CrucibleFEA
            </a>{' '}
            quadratic T10 structural meshes for one-way Fluid-Structure Interaction (FSI).
          </p>
        </div>
      </section>
    </div>
  );
};
