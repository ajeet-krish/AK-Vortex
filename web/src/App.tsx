import React, { Suspense, lazy } from 'react';
import { HashRouter, Navigate, Route, Routes } from 'react-router-dom';
import { AppShell } from './components/AppShell';

const HomePage = lazy(() => import('./pages/HomePage').then((m) => ({ default: m.HomePage })));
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
const VerificationPage = lazy(() =>
  import('./pages/VerificationPage').then((m) => ({ default: m.VerificationPage }))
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
            <Route path="/uav-wing" element={<UavWingPage />} />
            <Route path="/rear-wing-drs" element={<RearWingDrsPage />} />
            <Route path="/ducted-fan" element={<DuctedFanPage />} />
            <Route path="/finned-actuator" element={<FinnedActuatorPage />} />
            <Route path="/grid-fin" element={<GridFinPage />} />
            <Route path="/verification" element={<VerificationPage />} />
            <Route path="*" element={<Navigate to="/" replace />} />
          </Routes>
        </Suspense>
      </AppShell>
    </HashRouter>
  );
};

export default App;
