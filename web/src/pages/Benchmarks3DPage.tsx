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

export const Benchmarks3DPage: React.FC = () => {
  return (
    <MonographChapter
      chapterLabel="Chapter 11 | Tier 2 Verification"
      title="3D Incompressible Benchmarks"
      lead="To verify the D3Q19 Metal GPU solver and watertight STL voxelizer before running custom hardware studies, we benchmark three canonical 3D flows: the 3D cubic lid-driven cavity, flow past an STL sphere at Re = 100, and the 25-degree slant Ahmed automotive body."
    >
      <ReportSection number="7.1" title="3D Cubic Lid-Driven Cavity (Re = 100)">
        <MarginNote label="Parity">
          CPU vs. Metal GPU RMS velocity difference verified &lt; 1e-4 in automated unit tests.
        </MarginNote>
        <p>
          On a 48x48x48 cubic domain with Ladd moving-wall boundary conditions on the top lid (u_lid = 0.08), the
          3D solver develops the primary recirculation cell and end-wall secondary vortices cleanly in 708 ms.
        </p>
      </ReportSection>

      <StaticFigure
        src="./assets/images/benchmarks/3d_cavity_re100.png"
        alt="3D Cubic Cavity Re=100"
        figureNumber="Figure 7.1"
        caption="3D Cubic Lid-Driven Cavity (Re=100, 48x48x48): mid-plane z=0.5 velocity magnitude (turbo) with streamlines and vertical centerline u(y) profile."
      />

      <ReportSection number="7.2" title="3D Sphere STL Benchmark (Re = 100)">
        <p>
          A watertight 2,208-triangle sphere STL (D = 0.25 m) voxelized onto a 128x48x48 domain (1,216 solid cells)
          recovers <code>Cd = 0.6025</code> and exact zero lift (<code>Cl = 0.0000</code>) in 1,785 ms on Metal GPU.
        </p>
      </ReportSection>

      <WideBand>
        <CfdViewport
          url="./assets/data/cases3d/bench_3d_sphere_stl_re100_mesh.json"
          figureNumber="Figure 7.2"
          caption="Interactive 3D view of the Sphere STL benchmark (Re=100): surface speed contour (toggleable to Surface Cp and Pressure), mid-plane flow slice, and 3D streamlines."
          defaultField="speed"
          defaultColormap="turbo"
        />
      </WideBand>

      <StaticFigure
        src="./assets/images/cases3d/bench_3d_sphere_triptych3d.png"
        alt="3D Sphere STL surface triptych"
        figureNumber="Figure 7.2b"
        caption="Static 3D surface triptych for the Sphere STL benchmark (Re = 100): Flow Speed |V|, Surface Cp, and Static Pressure."
      />

      <StaticFigure
        src="./assets/images/benchmarks/3d_sphere_re100.png"
        alt="3D Sphere STL Re=100 flow"
        figureNumber="Figure 7.3"
        caption="3D Sphere STL (Re=100, 128x48x48): mid-plane velocity magnitude (turbo) with symmetric axisymmetric wake streamlines."
      />

      <ReportSection number="7.3" title="3D Ahmed Body 25-Degree Slant Back (STL)">
        <p>
          The Ahmed body is a standard automotive aerodynamics benchmark capturing 3D C-pillar counter-rotating vortices
          and rear-slant wake separation. On a 144x56x56 grid (4,956 solid cells), the solver resolves the slant
          separation bubble and wake deficit in 2,632 ms.
        </p>
      </ReportSection>

      <WideBand>
        <CfdViewport
          url="./assets/data/cases3d/bench_3d_ahmed_25deg_mesh.json"
          figureNumber="Figure 7.4"
          caption="Interactive 3D view of the 25-degree slant Ahmed body: surface speed contour (toggleable to Surface Cp and Pressure), mid-plane slice, and 3D wake streamlines."
          defaultField="speed"
          defaultColormap="turbo"
        />
      </WideBand>

      <StaticFigure
        src="./assets/images/cases3d/bench_3d_ahmed_triptych3d.png"
        alt="3D Ahmed Body 25 deg surface triptych"
        figureNumber="Figure 7.4b"
        caption="Static 3D surface triptych for the 25-degree slant Ahmed body: Flow Speed |V|, Surface Cp, and Static Pressure."
      />

      <StaticFigure
        src="./assets/images/benchmarks/3d_ahmed_25deg.png"
        alt="3D Ahmed Body 25 deg STL"
        figureNumber="Figure 7.5"
        caption="3D Ahmed Body 25 deg Slant (144x56x56): mid-plane velocity magnitude (turbo) and rear-slant wake separation."
      />

      <BooktabsTable
        tableNumber="Table 7.1"
        caption="Tier 2 3D incompressible Metal GPU benchmark summary (1,000 steps each; cad/sphere_d025.stl, cad/ahmed_body_25deg.stl, cases/bench_3d_*.json)."
        columns={[
          { key: 'case', header: '3D Benchmark' },
          { key: 'grid', header: 'Grid', align: 'right', mono: true },
          { key: 'cd', header: 'Cd', align: 'right', mono: true },
          { key: 'cl', header: 'Cl', align: 'right', mono: true },
          { key: 'time', header: 'Metal Time', align: 'right', mono: true },
        ]}
        rows={[
          { case: '3D Cubic Cavity (Re=100)', grid: '48x48x48', cd: 'n/a', cl: 'n/a', time: '708 ms' },
          { case: '3D Sphere STL (Re=100)', grid: '192x80x80', cd: '0.6364', cl: '0.0000', time: '6,172 ms' },
          { case: '3D Ahmed Body 25 deg (STL)', grid: '208x80x80', cd: '1.2254', cl: '0.3997', time: '6,742 ms' },
        ]}
      />
    </MonographChapter>
  );
};
