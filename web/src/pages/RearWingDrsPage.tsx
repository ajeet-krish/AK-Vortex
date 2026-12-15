import React from 'react';
import { CfdViewport } from '../components/CfdViewport';
import {
  BooktabsTable,
  MarginNote,
  MonographChapter,
  ReportSection,
  StaticFigure,
  StudyMetadataStrip,
  WideBand,
} from '../components/ReportPrimitives';

export const RearWingDrsPage: React.FC = () => {
  return (
    <MonographChapter
      chapterLabel="Chapter 06 | Automotive & Motorsport Aerodynamics"
      title="3D Motorsport Rear Wing with Endplates & DRS Flap"
      lead="How much downforce does a Drag Reduction System (DRS) shed when the upper flap opens on a straightaway? This 3D study compares a dual-element inverted cambered rear wing in DRS Closed (28 deg flap) and DRS Open (4 deg flap) configurations on a 160x64x64 grid."
    >
      <StudyMetadataStrip
        cadFile="cad/rear_wing_drs_closed.stl / _open.stl"
        caseFile="cases/3d_rear_wing_drs_*.json"
        meshSummary="224 x 88 x 88 (1,734,656 cells)"
        solverSummary="GPU-LBM-3D (Metal + Bouzidi, 10,408 ms)"
      />

      <ReportSection number="2.1" title="Dual-Element Wing & Slot-Gap Physics">
        <MarginNote label="DRS Delta">
          Opening the flap from 28 deg to 4 deg reduces downforce (-Cl) by 25.6% (from 2.5445 to 1.8929) and drag by 7.1%.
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
          caption="Interactive 3D ParaView-style view of the motorsport rear wing assembly. Toggle between DRS Closed (28 deg) and DRS Open (4 deg) to compare surface Cp and 3D wake streamlines."
          defaultField="cp"
          defaultColormap="RdBu_r"
        />
      </WideBand>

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
        caption="Measured aerodynamic comparison between DRS Closed and DRS Open on 160x64x64 Metal GPU (1,200 steps)."
        columns={[
          { key: 'config', header: 'Configuration' },
          { key: 'time', header: 'Grid / Time', align: 'right', mono: true },
          { key: 'faces', header: 'Surface Faces', align: 'right', mono: true },
          { key: 'df', header: 'Downforce (-Cl)', align: 'right', mono: true },
          { key: 'cd', header: 'Drag (Cd)', align: 'right', mono: true },
        ]}
        rows={[
          { config: 'DRS Closed (28 deg flap)', time: '224x88x88 | 10,408 ms', faces: '14,822', df: '2.5445', cd: '1.1321' },
          { config: 'DRS Open (4 deg flap)', time: '224x88x88 | 10,415 ms', faces: '14,322', df: '1.8929', cd: '1.0514' },
        ]}
      />
    </MonographChapter>
  );
};
