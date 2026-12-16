import React from 'react';
import { CfdViewport } from '../components/CfdViewport';
import {
  BooktabsTable,
  MarginNote,
  MonographChapter,
  ReportSection,
  StaticFigure,
  WideBand,
} from '../components/ReportPrimitives';

export const RearWingDrsPage: React.FC = () => {
  return (
    <MonographChapter
      chapterLabel="Chapter 06 | Automotive & Motorsport Aerodynamics"
      title="3D Motorsport Rear Wing with Endplates & DRS Flap"
      lead="How much downforce does a Drag Reduction System (DRS) shed when the upper flap opens on a straightaway? This 3D study compares a dual-element inverted cambered rear wing in DRS Closed (28 deg flap) and DRS Open (4 deg flap) configurations on a 160x64x64 grid."
    >
      <ReportSection number="2.1" title="Dual-Element Wing & Slot-Gap Physics">
        <MarginNote label="DRS Delta">
          Opening the flap from 28 deg to 4 deg reduces downforce (-Cl) by 35.4% (from 2.1692 to 1.4004) and drag by 5.4%.
        </MarginNote>
        <p>
          Motorsport rear wings use a high-camber mainplane paired with a slotted upper flap and full-chord endplates to
          energize the suction-side boundary layer and prevent tip leakage. When the DRS actuator flattens the upper
          flap, the slot-gap jet weakens and the suction peak collapses.
        </p>
      </ReportSection>

      <WideBand>
        <CfdViewport
          url="./assets/data/cases3d/3d_rear_wing_drs_closed_mesh.json"
          options={[
            { label: 'DRS Closed (28 deg)', url: './assets/data/cases3d/3d_rear_wing_drs_closed_mesh.json' },
            { label: 'DRS Open (4 deg)', url: './assets/data/cases3d/3d_rear_wing_drs_open_mesh.json' },
          ]}
          figureNumber="Figure 2.1"
          caption="Interactive 3D ParaView-style view of the motorsport rear wing assembly. Toggle between DRS Closed (28 deg) and DRS Open (4 deg) to compare surface speed (toggleable to Surface Cp and Pressure) and 3D wake streamlines."
          defaultField="speed"
          defaultColormap="turbo"
        />
      </WideBand>

      <StaticFigure
        src="./assets/images/cases3d/rear_wing_drs_triptych3d.png"
        alt="Rear wing DRS 3D surface triptych"
        figureNumber="Figure 2.1b"
        caption="Static 3D surface triptych comparing DRS Closed (28 deg) Speed, DRS Closed Surface Cp, and DRS Open (4 deg) Surface Cp."
      />

      <StaticFigure
        src="./assets/images/cases3d/rear_wing_drs_comparison.png"
        alt="DRS Closed vs Open comparison"
        figureNumber="Figure 2.2"
        caption="Quantitative force coefficient and efficiency comparison between DRS Closed (28 deg) and DRS Open (4 deg)."
      />

      <StaticFigure
        src="./assets/images/cases3d/3d_rear_wing_drs_closed_velocity.png"
        alt="Rear Wing DRS Closed velocity and streamlines"
        figureNumber="Figure 2.3"
        caption="Mid-span normalized velocity |V|/U_inf (turbo) for DRS Closed, showing slot-gap jet acceleration and downwash wake."
      />

      <StaticFigure
        src="./assets/images/cases3d/3d_rear_wing_drs_closed_cp.png"
        alt="Rear Wing DRS Closed Cp contour"
        figureNumber="Figure 2.4"
        caption="Mid-span pressure coefficient Cp (RdBu_r) highlighting the low-pressure suction zone beneath the inverted mainplane."
      />

      <BooktabsTable
        tableNumber="Table 2.1"
        caption="Measured aerodynamic comparison between DRS Closed and DRS Open on 224x88x88 Metal GPU (1,734,656 cells; cad/rear_wing_drs_*.stl, cases/3d_rear_wing_drs_*.json)."
        columns={[
          { key: 'config', header: 'Configuration' },
          { key: 'time', header: 'Grid / Time', align: 'right', mono: true },
          { key: 'faces', header: 'Surface Faces', align: 'right', mono: true },
          { key: 'df', header: 'Downforce (-Cl)', align: 'right', mono: true },
          { key: 'cd', header: 'Drag (Cd)', align: 'right', mono: true },
        ]}
        rows={[
          { config: 'DRS Closed (28 deg flap)', time: '224x88x88 | 11,255 ms', faces: '15,346', df: '2.1692', cd: '1.3250' },
          { config: 'DRS Open (4 deg flap)', time: '224x88x88 | 11,291 ms', faces: '14,874', df: '1.4004', cd: '1.2534' },
        ]}
      />
    </MonographChapter>
  );
};
