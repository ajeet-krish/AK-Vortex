import React from 'react';
import { CfdViewer3D } from '../components/CfdViewer3D';
import { FigurePlate } from '../components/FigurePlate';

export const RearWingDrsPage: React.FC = () => {
  return (
    <article className="space-y-8">
      <header className="border-b border-[var(--rule-strong)] pb-6">
        <div className="font-mono text-xs uppercase tracking-widest text-[var(--accent-blueprint)] mb-2">
          Chapter 02 | Automotive &amp; Motorsport Aerodynamics
        </div>
        <h1 className="font-serif-body text-3xl font-semibold text-[var(--ink-primary)]">
          3D Motorsport Rear Wing with Endplates &amp; DRS Flap
        </h1>
        <div className="prose-monograph mt-4 max-w-[74ch]">
          <p>
            A dual-element inverted cambered rear wing assembly with full-chord endplates, evaluated in both{' '}
            <strong>DRS Closed</strong> (28 deg high-downforce flap) and <strong>DRS Open</strong> (4 deg low-drag flap)
            configurations on a 120x48x48 grid at Re = 1,000. Use the dataset toggle in the 3D viewer below to inspect
            how flattening the upper flap collapses the suction peak.
          </p>
        </div>
      </header>

      <section>
        <h2 className="font-serif-body text-xl font-semibold text-[var(--ink-primary)] mb-2">
          Interactive 3D Surface Pressure (<span className="font-mono">Cp</span>) Viewer
        </h2>
        <CfdViewer3D
          url="./assets/data/cases3d/3d_rear_wing_drs_closed_web.json"
          options={[
            { label: 'DRS Closed (28 deg)', url: './assets/data/cases3d/3d_rear_wing_drs_closed_web.json' },
            { label: 'DRS Open (4 deg)', url: './assets/data/cases3d/3d_rear_wing_drs_open_web.json' },
          ]}
          title="Motorsport Rear Wing"
        />
      </section>

      <section>
        <h2 className="font-serif-body text-xl font-semibold text-[var(--ink-primary)] mb-2">
          DRS Closed vs. DRS Open Comparison
        </h2>
        <FigurePlate
          src="./assets/images/cases3d/rear_wing_drs_comparison.png"
          alt="DRS Closed vs Open comparison"
          figureNumber="FIG 2.1"
          caption="Opening the DRS flap reduces total downforce (-Cl) by 65.7% (from 0.7384 down to 0.2531)."
        />
        <FigurePlate
          src="./assets/images/cases3d/3d_rear_wing_drs_closed_analysis.png"
          alt="Rear Wing DRS Closed flow analysis"
          figureNumber="FIG 2.2"
          caption="DRS Closed (28 deg): strong suction peak under the mainplane and flap slot gap, generating high downforce."
        />
      </section>

      <section>
        <h2 className="font-serif-body text-xl font-semibold text-[var(--ink-primary)] mb-3">
          Measured Aerodynamic Comparison
        </h2>
        <div className="overflow-x-auto rounded-[2px] border border-[var(--rule-hairline)] bg-[var(--bg-plate)]">
          <table className="w-full text-sm border-collapse">
            <thead>
              <tr className="border-b border-[var(--rule-strong)] bg-[var(--bg-tint)] font-mono text-xs uppercase text-[var(--ink-muted)]">
                <th className="py-2.5 px-4 text-left">Configuration</th>
                <th className="py-2.5 px-4 text-right">Grid / Time (Metal)</th>
                <th className="py-2.5 px-4 text-right">Surface Faces</th>
                <th className="py-2.5 px-4 text-right">Downforce (-Cl)</th>
                <th className="py-2.5 px-4 text-right">Drag (Cd)</th>
                <th className="py-2.5 px-4 text-right">Surface Cp Range</th>
              </tr>
            </thead>
            <tbody className="divide-y divide-[var(--rule-hairline)]">
              <tr>
                <td className="py-2.5 px-4 font-medium">DRS Closed (28 deg flap)</td>
                <td className="py-2.5 px-4 text-right font-mono tabular-nums">120x48x48 | 1,542 ms</td>
                <td className="py-2.5 px-4 text-right font-mono tabular-nums">4,104</td>
                <td className="py-2.5 px-4 text-right font-mono tabular-nums font-semibold">0.7384</td>
                <td className="py-2.5 px-4 text-right font-mono tabular-nums">1.0769</td>
                <td className="py-2.5 px-4 text-right font-mono tabular-nums">[-1.524, +1.241]</td>
              </tr>
              <tr>
                <td className="py-2.5 px-4 font-medium">DRS Open (4 deg flap)</td>
                <td className="py-2.5 px-4 text-right font-mono tabular-nums">120x48x48 | 1,553 ms</td>
                <td className="py-2.5 px-4 text-right font-mono tabular-nums">4,004</td>
                <td className="py-2.5 px-4 text-right font-mono tabular-nums font-semibold">0.2531</td>
                <td className="py-2.5 px-4 text-right font-mono tabular-nums">1.1909</td>
                <td className="py-2.5 px-4 text-right font-mono tabular-nums">[-1.544, +1.229]</td>
              </tr>
            </tbody>
          </table>
        </div>
      </section>
    </article>
  );
};
