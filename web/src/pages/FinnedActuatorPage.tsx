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

export const FinnedActuatorPage: React.FC = () => {
  return (
    <MonographChapter
      chapterLabel="Chapter 08 | Robotics & Thermal Cooling"
      title="3D Finned Robotics Actuator Housing in Crossflow"
      lead="How does forced cooling air flow around a finned humanoid or quadruped robot joint housing? This 160x64x64 Metal GPU study characterizes fin-tip jet acceleration, inter-fin recirculation, and bluff-body pressure drag at Re = 800."
    >
      <ReportSection number="4.1" title="Crossflow Separation & Cooling Fin Channels">
        <MarginNote label="Robotics Context">
          Companion geometry to CrucibleFEA Chapter 05 (Humanoid Robot Joint Housing).
        </MarginNote>
        <p>
          High-torque robotics actuators reject continuous copper losses through radial aluminum fins. Understanding
          where airflow accelerates across fin tips versus where it stagnates in leeward inter-fin cavities guides
          shroud and fan placement.
        </p>
      </ReportSection>

      <WideBand>
        <CfdViewport
          url="./assets/data/cases3d/3d_finned_actuator_mesh.json"
          figureNumber="Figure 4.1"
          caption="Interactive 3D ParaView-style view of the 6-fin robotics actuator housing with surface speed contour (toggleable to Surface Cp and Pressure), mid-plane flow slice, and 3D streamlines."
          defaultField="speed"
          defaultColormap="turbo"
        />
      </WideBand>

      <StaticFigure
        src="./assets/images/cases3d/finned_actuator_triptych3d.png"
        alt="Finned actuator 3D surface triptych"
        figureNumber="Figure 4.1b"
        caption="Static 3D surface triptych showing Flow Speed |V| (turbo), Surface Pressure Cp (RdBu_r), and Static Pressure (viridis) on the 6-fin actuator housing."
      />

      <StaticFigure
        src="./assets/images/cases3d/3d_finned_actuator_velocity.png"
        alt="Finned Actuator velocity and streamlines"
        figureNumber="Figure 4.2"
        caption="Mid-plane normalized velocity |V|/U_inf (turbo) showing 1.70x tip-jet acceleration and broad leeward wake separation."
      />

      <StaticFigure
        src="./assets/images/cases3d/3d_finned_actuator_cp.png"
        alt="Finned Actuator Cp contour"
        figureNumber="Figure 4.3"
        caption="Mid-plane pressure coefficient Cp (RdBu_r) highlighting windward fin stagnation and low-pressure wake."
      />

      <StaticFigure
        src="./assets/images/cases3d/3d_finned_actuator_curve.png"
        alt="Finned Actuator wake profiles"
        figureNumber="Figure 4.4"
        caption="Downstream wake velocity profiles u(y)/U_inf at x/L = 0.55, 0.70, and 0.85."
      />

      <BooktabsTable
        tableNumber="Table 4.1"
        caption="Measured 3D aerodynamic telemetry for the finned actuator housing (160x64x64, 1,200 steps)."
        columns={[
          { key: 'metric', header: 'Measurement' },
          { key: 'value', header: 'Measured Value', align: 'right', mono: true },
          { key: 'notes', header: 'Engineering Interpretation' },
        ]}
        rows={[
          { metric: 'CAD / Case Config', value: 'cad/finned_actuator_housing.stl', notes: 'cases/3d_finned_actuator.json (GPU-LBM-3D Metal + Bouzidi)' },
          { metric: 'Domain Grid / Backend', value: '224x88x88 (Metal GPU)', notes: '1,734,656 cells solved in 10,483 ms' },
          { metric: 'Voxelized Solid / Surface Faces', value: '37,953 / 13,058', notes: 'OpenCASCADE cylindrical core + 6 radial cooling fins' },
          { metric: 'Drag Coefficient (Cd)', value: '1.8313', notes: 'High bluff-body drag across radial fins' },
          { metric: 'Lift Coefficient (Cl)', value: '-0.0003', notes: 'Near-zero net lift due to top-bottom fin symmetry' },
          { metric: 'Max Flow Speed', value: '0.1036 (1.73x U_inf)', notes: 'Peak acceleration over upper and lower fin tips' },
        ]}
      />
    </MonographChapter>
  );
};
