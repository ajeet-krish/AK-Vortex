import React from 'react';
import { CfdViewer3D } from '../components/CfdViewer3D';
import { FigurePlate } from '../components/FigurePlate';

export const DuctedFanPage: React.FC = () => {
  return (
    <article className="space-y-8">
      <header className="border-b border-[var(--rule-strong)] pb-6">
        <div className="font-mono text-xs uppercase tracking-widest text-[var(--accent-blueprint)] mb-2">
          Chapter 03 | Turbomachinery &amp; Propulsors
        </div>
        <h1 className="font-serif-body text-3xl font-semibold text-[var(--ink-primary)]">
          3D Ducted Fan Shroud with Hub &amp; Stator Struts
        </h1>
        <div className="prose-monograph mt-4 max-w-[74ch]">
          <p>
            An axisymmetric bellmouth inlet shroud paired with a central nosecone hub and four radial stator struts
            (<code>cad/ducted_fan_shroud.stl</code>), solved on a 120x48x48 grid at Re = 1,000 to inspect internal
            throat acceleration, hub wake recovery, and surface pressure distribution.
          </p>
        </div>
      </header>

      <section>
        <h2 className="font-serif-body text-xl font-semibold text-[var(--ink-primary)] mb-2">
          Interactive 3D Surface Pressure (<span className="font-mono">Cp</span>) Viewer
        </h2>
        <CfdViewer3D
          url="./assets/data/cases3d/3d_ducted_fan_shroud_web.json"
          title="3D Ducted Fan Shroud"
        />
      </section>

      <section>
        <h2 className="font-serif-body text-xl font-semibold text-[var(--ink-primary)] mb-2">
          Mid-Plane Contours &amp; Wake Profile
        </h2>
        <FigurePlate
          src="./assets/images/cases3d/3d_ducted_fan_shroud_analysis.png"
          alt="Ducted Fan Shroud flow analysis"
          figureNumber="FIG 3.1"
          caption="Internal flow acceleration through the bellmouth throat (|V|/U_inf up to 1.53) and symmetric hub wake recovery downstream."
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
                <td className="py-2.5 px-4 text-right font-mono tabular-nums">120 x 48 x 48 (Metal GPU)</td>
                <td className="py-2.5 px-4 text-[var(--ink-secondary)]">276,480 total cells solved in 1,549 ms (1,000 steps)</td>
              </tr>
              <tr>
                <td className="py-2.5 px-4">Voxelized Solid / Surface Faces</td>
                <td className="py-2.5 px-4 text-right font-mono tabular-nums">6,664 cells / 6,800 faces</td>
                <td className="py-2.5 px-4 text-[var(--ink-secondary)]">Shroud + nosecone hub + 4 radial stator struts</td>
              </tr>
              <tr>
                <td className="py-2.5 px-4">Drag / Lift Coefficient (Cd / Cl)</td>
                <td className="py-2.5 px-4 text-right font-mono tabular-nums">1.0133 / 0.0000</td>
                <td className="py-2.5 px-4 text-[var(--ink-secondary)]">Exact zero net lift confirms axisymmetric geometry and solver symmetry</td>
              </tr>
              <tr>
                <td className="py-2.5 px-4">Peak Velocity / Surface Cp</td>
                <td className="py-2.5 px-4 text-right font-mono tabular-nums">0.0916 / [-2.120, +1.055]</td>
                <td className="py-2.5 px-4 text-[var(--ink-secondary)]">Strong throat suction (-2.120) and bellmouth lip stagnation (+1.055)</td>
              </tr>
            </tbody>
          </table>
        </div>
      </section>
    </article>
  );
};
