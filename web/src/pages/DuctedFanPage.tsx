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

export const DuctedFanPage: React.FC = () => {
  return (
    <MonographChapter
      chapterLabel="Chapter 07 | Turbomachinery & Propulsors"
      title="3D Ducted Fan Shroud with Hub & Stator Struts"
      lead="How does an axisymmetric bellmouth inlet shroud accelerate internal flow around a central nosecone hub and four radial stator struts? This 160x64x64 Metal GPU study quantifies throat acceleration, lip stagnation, and downstream wake recovery."
    >
      <ReportSection number="3.1" title="Internal Throat Acceleration & Symmetry">
        <MarginNote label="Symmetry Check">
          Axisymmetric shroud + 4 orthogonal struts yields Cl = 0.0000 exactly.
        </MarginNote>
        <p>
          Ducted propulsors rely on a smooth bellmouth lip to prevent inlet flow separation while contracting the
          streamtube into the rotor throat. The four radial stator struts structurally support the central hub and
          introduce localized trailing wakes visible in the downstream velocity profiles.
        </p>
      </ReportSection>

      <WideBand>
        <CfdViewport
          url="./assets/data/cases3d/3d_ducted_fan_shroud_mesh.json"
          figureNumber="Figure 3.1"
          caption="Interactive 3D ParaView-style view of the ducted fan shroud, central nosecone hub, and radial stator struts with surface speed contour (toggleable to Surface Cp and Pressure), mid-plane flow slice, and 3D streamlines."
          defaultField="speed"
          defaultColormap="turbo"
        />
      </WideBand>

      <StaticFigure
        src="./assets/images/cases3d/ducted_fan_shroud_triptych3d.png"
        alt="Ducted fan shroud 3D surface triptych"
        figureNumber="Figure 3.1b"
        caption="Static 3D surface triptych showing Flow Speed |V| (turbo), Surface Pressure Cp (RdBu_r), and Static Pressure (viridis) across the bellmouth shroud and stator struts."
      />

      <StaticFigure
        src="./assets/images/cases3d/3d_ducted_fan_shroud_velocity.png"
        alt="Ducted Fan Shroud velocity and streamlines"
        figureNumber="Figure 3.2"
        caption="Mid-plane normalized velocity |V|/U_inf (turbo) showing internal throat acceleration (up to 1.54x freestream) and hub wake."
      />

      <StaticFigure
        src="./assets/images/cases3d/3d_ducted_fan_shroud_cp.png"
        alt="Ducted Fan Shroud Cp contour"
        figureNumber="Figure 3.3"
        caption="Mid-plane pressure coefficient Cp (RdBu_r) highlighting bellmouth lip stagnation and internal throat suction."
      />

      <StaticFigure
        src="./assets/images/cases3d/3d_ducted_fan_shroud_curve.png"
        alt="Ducted Fan Shroud wake profiles"
        figureNumber="Figure 3.4"
        caption="Downstream wake velocity profiles u(y)/U_inf at x/L = 0.55, 0.70, and 0.85 showing axisymmetric hub deficit recovery."
      />

      <BooktabsTable
        tableNumber="Table 3.1"
        caption="Measured 3D aerodynamic telemetry for the ducted fan shroud (160x64x64, 1,200 steps)."
        columns={[
          { key: 'metric', header: 'Measurement' },
          { key: 'value', header: 'Measured Value', align: 'right', mono: true },
          { key: 'notes', header: 'Engineering Interpretation' },
        ]}
        rows={[
          { metric: 'CAD / Case Config', value: 'cad/ducted_fan_shroud.stl', notes: 'cases/3d_ducted_fan_shroud.json (GPU-LBM-3D Metal + Bouzidi)' },
          { metric: 'Domain Grid / Backend', value: '224x88x88 (Metal GPU)', notes: '1,734,656 cells solved in 11,145 ms' },
          { metric: 'Voxelized Solid / Surface Faces', value: '44,450 / 22,324', notes: 'OpenCASCADE bellmouth shroud + hub + 4 radial stator struts' },
          { metric: 'Drag Coefficient (Cd)', value: '0.2813', notes: 'Low streamlined shroud drag with Bouzidi curved wall treatment' },
          { metric: 'Lift Coefficient (Cl)', value: '0.0005', notes: 'Near-zero net lift confirms axisymmetric symmetry' },
          { metric: 'Max Flow Speed', value: '0.0921 (1.54x U_inf)', notes: 'Venturi acceleration inside the shroud throat' },
        ]}
      />
    </MonographChapter>
  );
};
