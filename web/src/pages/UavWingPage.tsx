import React from 'react';
import { CfdViewer3D } from '../components/CfdViewer3D';
import { FigurePlate } from '../components/FigurePlate';
import { MathFormula } from '../components/MathFormula';

export const UavWingPage: React.FC = () => {
  return (
    <article className="space-y-8">
      <header className="border-b border-[var(--rule-strong)] pb-6">
        <div className="font-mono text-xs uppercase tracking-widest text-[var(--accent-blueprint)] mb-2">
          Chapter 01 | Aerospace &amp; UAV Aerodynamics
        </div>
        <h1 className="font-serif-body text-3xl font-semibold text-[var(--ink-primary)]">
          3D Swept UAV Wing with Blended Winglet
        </h1>
        <div className="prose-monograph mt-4 max-w-[74ch]">
          <p>
            A swept, tapered NACA 2412 wing lofted from root chord 0.38 m to tip chord 0.19 m with an upturned blended
            winglet, pitched at 6 deg angle of attack. Ingested from watertight CAD (<code>cad/uav_wing_winglet.stl</code>)
            on a 120x48x56 Cartesian grid and solved for 1,000 steps using D3Q19 Regularized LBM + Smagorinsky LES on
            Apple Silicon Metal GPU.
          </p>
        </div>
      </header>

      <section>
        <h2 className="font-serif-body text-xl font-semibold text-[var(--ink-primary)] mb-2">
          Interactive 3D Surface Pressure (<span className="font-mono">Cp</span>) Viewer
        </h2>
        <CfdViewer3D
          url="./assets/data/cases3d/3d_uav_wing_winglet_web.json"
          title="3D Swept UAV Wing with Winglet"
        />
      </section>

      <section>
        <h2 className="font-serif-body text-xl font-semibold text-[var(--ink-primary)] mb-2">
          Mid-Plane Contours &amp; Governing Formulation
        </h2>
        <div className="prose-monograph max-w-[74ch]">
          <p>
            At each lattice node, post-streaming populations are projected onto the second-order Hermite non-equilibrium
            stress tensor <MathFormula tex="\Pi^{(1)}_{\alpha\beta}" /> before relaxation with Smagorinsky eddy viscosity:
          </p>
        </div>
        <MathFormula
          display
          tex="f_i^{\text{out}} = f_i^{\text{eq}}(\rho, \mathbf{u}) + \left(1 - \frac{1}{\tau_{\text{eff}}}\right) \frac{w_i}{2 c_s^4} \left( c_{i\alpha} c_{i\beta} - c_s^2 \delta_{\alpha\beta} \right) \Pi^{(1)}_{\alpha\beta}"
        />
        <FigurePlate
          src="./assets/images/cases3d/3d_uav_wing_winglet_analysis.png"
          alt="UAV Wing 3-panel flow analysis"
          figureNumber="FIG 1.1"
          caption="Mid-span velocity magnitude (jet), signed pressure coefficient Cp (RdBu_r), and downstream wake profiles at x/L = 0.60 and x/L = 0.80."
        />
      </section>

      <section>
        <h2 className="font-serif-body text-xl font-semibold text-[var(--ink-primary)] mb-3">
          Measured Solver Telemetry
        </h2>
        <div className="overflow-x-auto rounded-[2px] border border-[var(--rule-hairline)] bg-[var(--bg-plate)]">
          <table className="w-full text-sm border-collapse">
            <thead>
              <tr className="border-b border-[var(--rule-strong)] bg-[var(--bg-tint)] font-mono text-xs uppercase text-[var(--ink-muted)]">
                <th className="py-2.5 px-4 text-left">Parameter / Metric</th>
                <th className="py-2.5 px-4 text-right">Measured Value</th>
                <th className="py-2.5 px-4 text-left">Engineering Interpretation</th>
              </tr>
            </thead>
            <tbody className="divide-y divide-[var(--rule-hairline)]">
              <tr>
                <td className="py-2.5 px-4">Grid Resolution / Backend</td>
                <td className="py-2.5 px-4 text-right font-mono tabular-nums">120 x 48 x 56 (Metal GPU)</td>
                <td className="py-2.5 px-4 text-[var(--ink-secondary)]">322,560 D3Q19 cells solved in 1,840 ms (1,000 steps)</td>
              </tr>
              <tr>
                <td className="py-2.5 px-4">Voxelized Solid / Surface Faces</td>
                <td className="py-2.5 px-4 text-right font-mono tabular-nums">607 cells / 1,040 faces</td>
                <td className="py-2.5 px-4 text-[var(--ink-secondary)]">Watertight STL ray-cast parity voxelization</td>
              </tr>
              <tr>
                <td className="py-2.5 px-4">Lift Coefficient (Cl)</td>
                <td className="py-2.5 px-4 text-right font-mono tabular-nums font-semibold">+0.6957</td>
                <td className="py-2.5 px-4 text-[var(--ink-secondary)]">Positive upward lift from 6 deg AoA + NACA 2412 camber</td>
              </tr>
              <tr>
                <td className="py-2.5 px-4">Drag Coefficient (Cd)</td>
                <td className="py-2.5 px-4 text-right font-mono tabular-nums">0.6816</td>
                <td className="py-2.5 px-4 text-[var(--ink-secondary)]">Combined pressure and form drag at Re = 1,000</td>
              </tr>
              <tr>
                <td className="py-2.5 px-4">Surface Cp Range</td>
                <td className="py-2.5 px-4 text-right font-mono tabular-nums">[-0.764, +1.075]</td>
                <td className="py-2.5 px-4 text-[var(--ink-secondary)]">Leading-edge stagnation (+1.075) and upper-surface suction (-0.764)</td>
              </tr>
            </tbody>
          </table>
        </div>
      </section>
    </article>
  );
};
