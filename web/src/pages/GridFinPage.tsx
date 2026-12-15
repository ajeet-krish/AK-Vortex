import React from 'react';
import { CfdViewer3D } from '../components/CfdViewer3D';
import { FigurePlate } from '../components/FigurePlate';
import { MathFormula } from '../components/MathFormula';

export const GridFinPage: React.FC = () => {
  return (
    <article className="space-y-8">
      <header className="border-b border-[var(--rule-strong)] pb-6">
        <div className="font-mono text-xs uppercase tracking-widest text-[var(--accent-vermilion)] mb-2">
          Chapter 05 | High-Mach Supersonic Compressible FVM
        </div>
        <h1 className="font-serif-body text-3xl font-semibold text-[var(--ink-primary)]">
          3D Supersonic Titanium Grid Fin (Ma = 2.5)
        </h1>
        <div className="prose-monograph mt-4 max-w-[74ch]">
          <p>
            A 9-cell aerospace titanium lattice grid fin (<code>cad/titanium_grid_fin.stl</code>) in{' '}
            <MathFormula tex="Ma_\infty = 2.5" /> supersonic flow (<MathFormula tex="\gamma = 1.4" />), solved using
            AK-Vortex's dedicated 3D Finite-Volume Euler solver (<code>vortex-compressible</code>: HLLC Riemann flux,
            MUSCL minmod TVD limiter, and SSP-RK2 time integration).
          </p>
        </div>
      </header>

      <section>
        <h2 className="font-serif-body text-xl font-semibold text-[var(--ink-primary)] mb-2">
          Interactive 3D Surface Pressure (<span className="font-mono">Cp</span>) Viewer
        </h2>
        <CfdViewer3D
          url="./assets/data/cases3d/3d_titanium_grid_fin_m25_web.json"
          title="3D Supersonic Titanium Grid Fin (Ma=2.5)"
        />
      </section>

      <section>
        <h2 className="font-serif-body text-xl font-semibold text-[var(--ink-primary)] mb-2">
          Compressible Euler Formulation &amp; Shock Structure
        </h2>
        <MathFormula
          display
          tex="\frac{\partial \mathbf{U}}{\partial t} + \nabla \cdot \mathbf{F}(\mathbf{U}) = 0, \quad \mathbf{U} = \begin{bmatrix} \rho \\ \rho u \\ \rho v \\ \rho w \\ E \end{bmatrix}, \quad p = (\gamma - 1)\left(E - \frac{1}{2}\rho |\mathbf{u}|^2\right)"
        />
        <FigurePlate
          src="./assets/images/cases3d/3d_titanium_grid_fin_m25_analysis.png"
          alt="Supersonic Titanium Grid Fin Mach and Pressure Ratio"
          figureNumber="FIG 5.1"
          caption="Mid-plane Mach number (inferno), static pressure ratio p/p_inf (RdBu_r), and centerline axial shock profile showing bow/oblique shock compression (p_max/p_inf = 8.310)."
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
                <td className="py-2.5 px-4">Grid Resolution / Solver</td>
                <td className="py-2.5 px-4 text-right font-mono tabular-nums">80 x 40 x 40 (HLLC/MUSCL)</td>
                <td className="py-2.5 px-4 text-[var(--ink-secondary)]">128,000 cells solved in 950 ms (250 SSP-RK2 steps)</td>
              </tr>
              <tr>
                <td className="py-2.5 px-4">Voxelized Solid / Surface Faces</td>
                <td className="py-2.5 px-4 text-right font-mono tabular-nums">2,408 cells / 3,852 faces</td>
                <td className="py-2.5 px-4 text-[var(--ink-secondary)]">9-cell lattice frame + root mounting shaft</td>
              </tr>
              <tr>
                <td className="py-2.5 px-4">Wave Drag / Lift (Cd / Cl)</td>
                <td className="py-2.5 px-4 text-right font-mono tabular-nums font-semibold">1.4039 / +0.1714</td>
                <td className="py-2.5 px-4 text-[var(--ink-secondary)]">High supersonic wave drag on leading lattice edges; slight lift from root shaft</td>
              </tr>
              <tr>
                <td className="py-2.5 px-4">Peak Pressure Ratio (p_max / p_inf)</td>
                <td className="py-2.5 px-4 text-right font-mono tabular-nums">8.310</td>
                <td className="py-2.5 px-4 text-[var(--ink-secondary)]">Strong bow shock compression ahead of ribs (Rayleigh pitot limit ~8.53 at Ma=2.5)</td>
              </tr>
              <tr>
                <td className="py-2.5 px-4">Peak Local Mach / Surface Cp</td>
                <td className="py-2.5 px-4 text-right font-mono tabular-nums">2.790 / [-0.115, +1.475]</td>
                <td className="py-2.5 px-4 text-[var(--ink-secondary)]">Prandtl-Meyer expansion behind ribs and stagnation on windward faces</td>
              </tr>
            </tbody>
          </table>
        </div>
      </section>
    </article>
  );
};
