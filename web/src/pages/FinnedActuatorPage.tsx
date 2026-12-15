import React from 'react';
import { CfdViewer3D } from '../components/CfdViewer3D';
import { FigurePlate } from '../components/FigurePlate';

export const FinnedActuatorPage: React.FC = () => {
  return (
    <article className="space-y-8">
      <header className="border-b border-[var(--rule-strong)] pb-6">
        <div className="font-mono text-xs uppercase tracking-widest text-[var(--accent-blueprint)] mb-2">
          Chapter 04 | Robotics &amp; Thermal Cooling
        </div>
        <h1 className="font-serif-body text-3xl font-semibold text-[var(--ink-primary)]">
          3D Finned Robotics Actuator Housing in Crossflow
        </h1>
        <div className="prose-monograph mt-4 max-w-[74ch]">
          <p>
            A cylindrical robotics joint actuator housing with six radial aluminum cooling fins
            (<code>cad/finned_actuator_housing.stl</code>) under forced crossflow at Re = 800, characterizing fin-tip
            acceleration, inter-fin wake recirculation, and aerodynamic pressure drag.
          </p>
        </div>
      </header>

      <section>
        <h2 className="font-serif-body text-xl font-semibold text-[var(--ink-primary)] mb-2">
          Interactive 3D Surface Pressure (<span className="font-mono">Cp</span>) Viewer
        </h2>
        <CfdViewer3D
          url="./assets/data/cases3d/3d_finned_actuator_web.json"
          title="3D Finned Robotics Actuator"
        />
      </section>

      <section>
        <h2 className="font-serif-body text-xl font-semibold text-[var(--ink-primary)] mb-2">
          Mid-Plane Contours &amp; Wake Profile
        </h2>
        <FigurePlate
          src="./assets/images/cases3d/3d_finned_actuator_analysis.png"
          alt="Finned Actuator Housing flow analysis"
          figureNumber="FIG 4.1"
          caption="Crossflow separation off the radial cooling fins, showing high-velocity tip jets (|V|/U_inf up to 1.65) and a broad low-pressure wake behind the housing."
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
                <td className="py-2.5 px-4 text-[var(--ink-secondary)]">276,480 total cells solved in 1,560 ms (1,000 steps)</td>
              </tr>
              <tr>
                <td className="py-2.5 px-4">Voxelized Solid / Surface Faces</td>
                <td className="py-2.5 px-4 text-right font-mono tabular-nums">5,568 cells / 4,500 faces</td>
                <td className="py-2.5 px-4 text-[var(--ink-secondary)]">Cylindrical core + 6 radial cooling fins</td>
              </tr>
              <tr>
                <td className="py-2.5 px-4">Drag / Lift Coefficient (Cd / Cl)</td>
                <td className="py-2.5 px-4 text-right font-mono tabular-nums">1.8079 / 0.0000</td>
                <td className="py-2.5 px-4 text-[var(--ink-secondary)]">Bluff-body finned drag with zero net lift due to top-bottom symmetry</td>
              </tr>
              <tr>
                <td className="py-2.5 px-4">Peak Velocity / Surface Cp</td>
                <td className="py-2.5 px-4 text-right font-mono tabular-nums">0.0992 / [-2.546, +1.130]</td>
                <td className="py-2.5 px-4 text-[var(--ink-secondary)]">Fin-tip suction (-2.546) and windward fin stagnation (+1.130)</td>
              </tr>
            </tbody>
          </table>
        </div>
      </section>
    </article>
  );
};
