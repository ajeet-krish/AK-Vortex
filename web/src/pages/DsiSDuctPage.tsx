import React from 'react';
import { CfdViewport } from '../components/CfdViewport';
import {
  BooktabsTable,
  MarginNote,
  MonographChapter,
  MathBlock,
  ReportSection,
  StaticFigure,
  StudyMetadataStrip,
  WideBand,
} from '../components/ReportPrimitives';
import { MathFormula } from '../components/MathFormula';

export const DsiSDuctPage: React.FC = () => {
  return (
    <MonographChapter
      chapterLabel="Chapter 02 | Aerospace Propulsion (Compressible FVM)"
      title="Supersonic DSI & S-Duct Fighter Intake (Ma = 1.6)"
      lead="Modern stealth tactical aircraft replace heavy mechanical splitter plates with a 3D Diverterless Supersonic Inlet (DSI) compression bump paired with a curved S-duct diffuser. This study simulates internal S-duct shock compression at Ma = 1.6 and compares a smooth baseline bore against 4 internal vortex-generator (VG) vanes."
    >
      <StudyMetadataStrip
        cadFile="cad/dsi_sduct_vg.stl"
        caseFile="cases/3d_dsi_sduct_vg.json"
        meshSummary="160 x 72 x 72 (829,440 cells)"
        solverSummary="Compressible-FVM-3D (HLLC/MUSCL, 6,571 ms)"
      />

      <ReportSection number="2.1" title="DSI Compression & S-Duct Secondary Flow">
        <MarginNote label="AIP Distortion">
          Adding 4 lower-wall vortex generators reduces static pressure spread at the compressor face (x = 1.55 m)
          from 1.5431 to 1.5034 (-2.6%).
        </MarginNote>
        <p>
          An S-duct diffuser hides the turbine compressor face from radar line-of-sight by offsetting the duct
          centerline vertically (<MathFormula tex="\Delta y = 0.20\text{ m}" /> over <MathFormula tex="1.00\text{ m}" />
          ). However, the adverse pressure gradient along the lower bend drives boundary-layer separation and
          counter-rotating Dean vortices that degrade flow uniformity at the Aerodynamic Interface Plane (AIP):
        </p>
        <MathBlock
          tex="\Delta p_{\text{spread}} = \frac{p_{\max} - p_{\min}}{|\bar{p}_{\text{AIP}}|}, \qquad \bar{Ma}_{\text{AIP}} = \frac{1}{A_{\text{AIP}}} \iint_{A_{\text{AIP}}} Ma(y, z)\,dA"
          eqNumber="2.1"
          caption="Compressor-face (AIP) pressure distortion spread and area-averaged Mach number evaluated at x = 1.55 m."
        />
      </ReportSection>

      <WideBand>
        <CfdViewport
          url="./assets/data/cases3d/3d_dsi_sduct_vg_mesh.json"
          figureNumber="Figure 2.1"
          caption="Interactive 3D view of the DSI & S-Duct Fighter Intake (VG configuration) at Ma = 1.6: open thick-walled nacelle, forward 3D DSI bump, mid-plane Mach/Cp slice, and internal 3D streamlines."
          defaultField="cp"
          defaultColormap="RdBu_r"
        />
      </WideBand>

      <StaticFigure
        src="./assets/images/cases3d/dsi_sduct_aip.png"
        alt="DSI S-Duct AIP compressor face uniformity comparison"
        figureNumber="Figure 2.2"
        caption="Cross-sectional Aerodynamic Interface Plane (AIP, x = 1.55 m) Mach contours comparing the smooth baseline S-duct (p_spread = 1.5431) against the 4-vane vortex-generator configuration (p_spread = 1.5034)."
      />

      <StaticFigure
        src="./assets/images/cases3d/3d_dsi_sduct_vg_velocity.png"
        alt="DSI S-Duct mid-plane Mach number and streamlines"
        figureNumber="Figure 2.3"
        caption="Mid-plane Mach number (inferno) and streamlines showing external oblique shock off the 3D DSI bump and internal S-bend flow deceleration."
      />

      <StaticFigure
        src="./assets/images/cases3d/3d_dsi_sduct_vg_cp.png"
        alt="DSI S-Duct mid-plane Cp contour"
        figureNumber="Figure 2.4"
        caption="Mid-plane pressure coefficient Cp (RdBu_r) highlighting cowl-lip stagnation and internal diffuser pressure recovery."
      />

      <BooktabsTable
        tableNumber="Table 2.1"
        caption="Measured 3D compressible FVM comparison between Baseline S-Duct and Vortex-Generator (VG) S-Duct at Ma = 1.6 (160x72x72)."
        columns={[
          { key: 'metric', header: 'Measurement' },
          { key: 'base', header: 'Baseline S-Duct', align: 'right', mono: true },
          { key: 'vg', header: 'With 4x VGs', align: 'right', mono: true },
          { key: 'notes', header: 'Engineering Interpretation' },
        ]}
        rows={[
          { metric: 'AIP Mean Mach (x = 1.55 m)', base: '1.2339', vg: '1.2346', notes: 'Slight internal mass-flow recovery with VGs' },
          { metric: 'AIP Pressure Spread', base: '1.5431', vg: '1.5034', notes: '-2.6% pressure distortion spread at compressor face' },
          { metric: 'Nacelle Drag (Cd)', base: '0.6450', vg: '0.6794', notes: '+5.3% parasitic drag penalty from internal VG vanes' },
          { metric: 'Nacelle Lift (Cl)', base: '-0.5509', vg: '-0.5658', notes: 'Downward force from upward S-duct momentum turning' },
          { metric: 'Peak Mach (a_inf = 1.0)', base: '1.8407', vg: '1.8271', notes: 'Cowl-lip expansion peak' },
          { metric: 'Voxelized Solid / Faces', base: '18,342 / 15,258', vg: '18,346 / 15,814', notes: 'Open-ended thick-walled S-duct + DSI compression bump' },
        ]}
      />
    </MonographChapter>
  );
};
