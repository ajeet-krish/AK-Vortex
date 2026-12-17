import React, { Suspense, lazy } from 'react';
import { HashRouter, Navigate, Route, Routes } from 'react-router-dom';
import { AppShell } from './components/AppShell';

const HomePage = lazy(() => import('./pages/HomePage').then((m) => ({ default: m.HomePage })));
const ReentryCapsulePage = lazy(() =>
  import('./pages/ReentryCapsulePage').then((m) => ({ default: m.ReentryCapsulePage }))
);
const DsiSDuctPage = lazy(() =>
  import('./pages/DsiSDuctPage').then((m) => ({ default: m.DsiSDuctPage }))
);
const VenturiDiffuserPage = lazy(() =>
  import('./pages/VenturiDiffuserPage').then((m) => ({ default: m.VenturiDiffuserPage }))
);
const TeslaValvePage = lazy(() =>
  import('./pages/TeslaValvePage').then((m) => ({ default: m.TeslaValvePage }))
);
const UavWingPage = lazy(() => import('./pages/UavWingPage').then((m) => ({ default: m.UavWingPage })));
const RearWingDrsPage = lazy(() =>
  import('./pages/RearWingDrsPage').then((m) => ({ default: m.RearWingDrsPage }))
);
const DuctedFanPage = lazy(() =>
  import('./pages/DuctedFanPage').then((m) => ({ default: m.DuctedFanPage }))
);
const FinnedActuatorPage = lazy(() =>
  import('./pages/FinnedActuatorPage').then((m) => ({ default: m.FinnedActuatorPage }))
);
const GridFinPage = lazy(() => import('./pages/GridFinPage').then((m) => ({ default: m.GridFinPage })));
const RocketInjectorPage = lazy(() =>
  import('./pages/RocketInjectorPage').then((m) => ({ default: m.RocketInjectorPage }))
);
const GtWingFsiPage = lazy(() =>
  import('./pages/GtWingFsiPage').then((m) => ({ default: m.GtWingFsiPage }))
);
const Benchmarks2DPage = lazy(() =>
  import('./pages/Benchmarks2DPage').then((m) => ({ default: m.Benchmarks2DPage }))
);
const Benchmarks3DPage = lazy(() =>
  import('./pages/Benchmarks3DPage').then((m) => ({ default: m.Benchmarks3DPage }))
);
const BenchmarksCompressiblePage = lazy(() =>
  import('./pages/BenchmarksCompressiblePage').then((m) => ({
    default: m.BenchmarksCompressiblePage,
  }))
);

const RouteFallback: React.FC = () => (
  <div className="mx-auto max-w-[74ch] py-16 font-mono text-xs text-[var(--ink-muted)]">
    Loading chapter...
  </div>
);

export const App: React.FC = () => {
  return (
    <HashRouter>
      <AppShell>
        <Suspense fallback={<RouteFallback />}>
          <Routes>
            <Route path="/" element={<HomePage />} />
            <Route path="/reentry-capsule" element={<ReentryCapsulePage />} />
            <Route path="/dsi-sduct" element={<DsiSDuctPage />} />
            <Route path="/venturi-diffuser" element={<VenturiDiffuserPage />} />
            <Route path="/tesla-valve" element={<TeslaValvePage />} />
            <Route path="/uav-wing" element={<UavWingPage />} />
            <Route path="/rear-wing-drs" element={<RearWingDrsPage />} />
            <Route path="/ducted-fan" element={<DuctedFanPage />} />
            <Route path="/finned-actuator" element={<FinnedActuatorPage />} />
            <Route path="/grid-fin" element={<GridFinPage />} />
            <Route path="/rocket-injector" element={<RocketInjectorPage />} />
            <Route path="/gt-wing-fsi" element={<GtWingFsiPage />} />
            <Route path="/benchmarks-2d" element={<Benchmarks2DPage />} />
            <Route path="/benchmarks-3d" element={<Benchmarks3DPage />} />
            <Route path="/benchmarks-compressible" element={<BenchmarksCompressiblePage />} />
            <Route path="*" element={<Navigate to="/" replace />} />
          </Routes>
        </Suspense>
      </AppShell>
    </HashRouter>
  );
};

export default App;
