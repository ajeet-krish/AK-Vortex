import React, { useEffect, useRef, useState } from 'react';
import * as THREE from 'three';
import { OrbitControls } from 'three/examples/jsm/controls/OrbitControls.js';
import { RotateCcw, RefreshCw } from 'lucide-react';

interface SurfaceDataset {
  case_id: string;
  name: string;
  meta: {
    grid?: string;
    cd?: number;
    cl?: number;
    elapsed_ms?: number;
    backend?: string;
    surface_faces?: number;
  };
  cp_range: [number, number];
  points: [number, number, number][];
  cp: number[];
}

export interface ViewerDatasetOption {
  label: string;
  url: string;
}

interface CfdViewer3DProps {
  url: string;
  options?: ViewerDatasetOption[];
  title?: string;
}

function cpToRgb(cp: number, minCp: number, maxCp: number): [number, number, number] {
  const half = Math.max(Math.abs(minCp), Math.abs(maxCp), 0.5);
  const t = Math.max(0, Math.min(1, (cp + half) / (2 * half)));
  if (t < 0.5) {
    const k = t * 2.0;
    return [0.13 + k * (0.97 - 0.13), 0.4 + k * (0.97 - 0.4), 0.67 + k * (0.97 - 0.67)];
  }
  const k = (t - 0.5) * 2.0;
  return [0.97 + k * (0.7 - 0.97), 0.97 + k * (0.09 - 0.97), 0.97 + k * (0.17 - 0.97)];
}

export const CfdViewer3D: React.FC<CfdViewer3DProps> = ({ url, options, title }) => {
  const containerRef = useRef<HTMLDivElement | null>(null);
  const controlsRef = useRef<OrbitControls | null>(null);
  const cameraRef = useRef<THREE.PerspectiveCamera | null>(null);
  const sceneRef = useRef<THREE.Scene | null>(null);
  const pointsRef = useRef<THREE.Points | null>(null);

  const [activeUrl, setActiveUrl] = useState(url);
  const [autoRotate, setAutoRotate] = useState(true);
  const [pointSize, setPointSize] = useState(0.036);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);
  const [metaText, setMetaText] = useState('Initializing 3D surface...');
  const [cpBounds, setCpBounds] = useState<[number, number]>([-1.0, 1.0]);

  useEffect(() => {
    setActiveUrl(url);
  }, [url]);

  useEffect(() => {
    const el = containerRef.current;
    if (!el) return;

    let renderer: THREE.WebGLRenderer;
    try {
      renderer = new THREE.WebGLRenderer({ antialias: true, alpha: true });
    } catch {
      setError('WebGL is unavailable in this browser context.');
      setLoading(false);
      return;
    }

    const w = el.clientWidth || 720;
    const h = el.clientHeight || 420;

    const scene = new THREE.Scene();
    sceneRef.current = scene;

    const camera = new THREE.PerspectiveCamera(42, w / h, 0.01, 50);
    camera.position.set(1.2, 0.65, 1.35);
    cameraRef.current = camera;

    renderer.setSize(w, h);
    renderer.setPixelRatio(Math.min(window.devicePixelRatio, 2));
    el.innerHTML = '';
    el.appendChild(renderer.domElement);

    const controls = new OrbitControls(camera, renderer.domElement);
    controls.enableDamping = true;
    controls.autoRotate = autoRotate;
    controls.autoRotateSpeed = 1.1;
    controlsRef.current = controls;

    const ro = new ResizeObserver(() => {
      if (!el) return;
      const nw = el.clientWidth;
      const nh = el.clientHeight;
      if (!nw || !nh) return;
      camera.aspect = nw / nh;
      camera.updateProjectionMatrix();
      renderer.setSize(nw, nh);
    });
    ro.observe(el);

    let rafId = 0;
    const animate = () => {
      rafId = requestAnimationFrame(animate);
      controls.update();
      renderer.render(scene, camera);
    };
    animate();

    return () => {
      cancelAnimationFrame(rafId);
      ro.disconnect();
      controls.dispose();
      if (pointsRef.current) {
        pointsRef.current.geometry.dispose();
        (pointsRef.current.material as THREE.Material).dispose();
      }
      renderer.dispose();
      if (renderer.domElement.parentNode === el) {
        el.removeChild(renderer.domElement);
      }
    };
  }, []);

  useEffect(() => {
    if (controlsRef.current) {
      controlsRef.current.autoRotate = autoRotate;
    }
  }, [autoRotate]);

  useEffect(() => {
    if (pointsRef.current) {
      const mat = pointsRef.current.material as THREE.PointsMaterial;
      mat.size = pointSize;
    }
  }, [pointSize]);

  useEffect(() => {
    let cancelled = false;
    const loadData = async () => {
      setLoading(true);
      setError(null);
      try {
        const res = await fetch(activeUrl);
        if (!res.ok) throw new Error(`HTTP ${res.status}`);
        const data: SurfaceDataset = await res.json();
        if (cancelled) return;

        const scene = sceneRef.current;
        if (!scene) return;

        if (pointsRef.current) {
          scene.remove(pointsRef.current);
          pointsRef.current.geometry.dispose();
          (pointsRef.current.material as THREE.Material).dispose();
          pointsRef.current = null;
        }

        const pts = data.points;
        const cps = data.cp;
        const [cpMin, cpMax] = data.cp_range || [-1.0, 1.0];
        const n = pts.length || 1;

        let cx = 0;
        let cy = 0;
        let cz = 0;
        for (const p of pts) {
          cx += p[0];
          cy += p[1];
          cz += p[2];
        }
        cx /= n;
        cy /= n;
        cz /= n;

        let maxSpan = 0.01;
        for (const p of pts) {
          maxSpan = Math.max(
            maxSpan,
            Math.abs(p[0] - cx),
            Math.abs(p[1] - cy),
            Math.abs(p[2] - cz)
          );
        }
        const scale = 0.7 / maxSpan;

        const positions = new Float32Array(n * 3);
        const colors = new Float32Array(n * 3);
        for (let i = 0; i < n; i++) {
          positions[i * 3] = (pts[i][0] - cx) * scale;
          positions[i * 3 + 1] = (pts[i][1] - cy) * scale;
          positions[i * 3 + 2] = (pts[i][2] - cz) * scale;
          const [r, g, b] = cpToRgb(cps[i], cpMin, cpMax);
          colors[i * 3] = r;
          colors[i * 3 + 1] = g;
          colors[i * 3 + 2] = b;
        }

        const geom = new THREE.BufferGeometry();
        geom.setAttribute('position', new THREE.BufferAttribute(positions, 3));
        geom.setAttribute('color', new THREE.BufferAttribute(colors, 3));
        const mat = new THREE.PointsMaterial({
          size: pointSize,
          vertexColors: true,
          sizeAttenuation: true,
        });

        const obj = new THREE.Points(geom, mat);
        pointsRef.current = obj;
        scene.add(obj);

        const half = Math.max(Math.abs(cpMin), Math.abs(cpMax), 0.5);
        setCpBounds([-half, half]);
        const m = data.meta || {};
        setMetaText(
          `${title || data.name} | ${m.grid || ''} | Cd=${m.cd ?? 'n/a'} Cl=${m.cl ?? 'n/a'}`
        );
        setLoading(false);
      } catch (e) {
        if (!cancelled) {
          setError(`Failed to load 3D surface dataset (${String(e)}).`);
          setLoading(false);
        }
      }
    };
    loadData();
    return () => {
      cancelled = true;
    };
  }, [activeUrl, title]);

  const resetView = () => {
    if (cameraRef.current && controlsRef.current) {
      cameraRef.current.position.set(1.2, 0.65, 1.35);
      controlsRef.current.target.set(0, 0, 0);
      controlsRef.current.update();
    }
  };

  return (
    <div className="my-6 rounded-[2px] border border-[var(--rule-hairline)] bg-[var(--bg-plate)] overflow-hidden">
      <div className="flex flex-wrap items-center justify-between gap-3 border-b border-[var(--rule-hairline)] bg-[var(--bg-tint)] px-3.5 py-2.5">
        <span className="font-mono text-xs font-medium text-[var(--ink-primary)] truncate">
          {metaText}
        </span>
        <div className="flex flex-wrap items-center gap-2">
          {options &&
            options.map((opt) => (
              <button
                key={opt.url}
                type="button"
                onClick={() => setActiveUrl(opt.url)}
                className={`rounded-[2px] border px-2.5 py-1 font-mono text-[11px] transition active:translate-y-px ${
                  activeUrl === opt.url
                    ? 'border-[var(--accent-blueprint)] bg-[var(--accent-blueprint)] text-white'
                    : 'border-[var(--rule-hairline)] bg-[var(--bg-plate)] text-[var(--ink-primary)] hover:border-[var(--ink-primary)]'
                }`}
              >
                {opt.label}
              </button>
            ))}

          <label className="inline-flex items-center gap-1.5 font-mono text-[11px] text-[var(--ink-secondary)] px-1">
            <span>Size</span>
            <input
              type="range"
              min={0.018}
              max={0.07}
              step={0.004}
              value={pointSize}
              onChange={(e) => setPointSize(parseFloat(e.target.value))}
              className="w-16 accent-[var(--accent-blueprint)]"
            />
          </label>

          <button
            type="button"
            onClick={() => setAutoRotate((r) => !r)}
            className={`inline-flex items-center gap-1 rounded-[2px] border px-2.5 py-1 font-mono text-[11px] transition active:translate-y-px ${
              autoRotate
                ? 'border-[var(--accent-blueprint)] bg-[var(--accent-blueprint)] text-white'
                : 'border-[var(--rule-hairline)] bg-[var(--bg-plate)] text-[var(--ink-primary)]'
            }`}
          >
            <RefreshCw className="h-3 w-3" strokeWidth={1.5} />
            <span>Orbit</span>
          </button>

          <button
            type="button"
            onClick={resetView}
            className="inline-flex items-center gap-1 rounded-[2px] border border-[var(--rule-hairline)] bg-[var(--bg-plate)] px-2.5 py-1 font-mono text-[11px] text-[var(--ink-primary)] transition hover:border-[var(--ink-primary)] active:translate-y-px"
          >
            <RotateCcw className="h-3 w-3" strokeWidth={1.5} />
            <span>Reset</span>
          </button>
        </div>
      </div>

      <div className="relative h-[400px] sm:h-[440px] w-full">
        <div ref={containerRef} className="h-full w-full" />
        {loading && (
          <div className="absolute inset-0 flex items-center justify-center bg-[var(--bg-plate)]/80 font-mono text-xs text-[var(--ink-muted)]">
            Loading 3D surface pressure field...
          </div>
        )}
        {error && (
          <div className="absolute inset-0 flex items-center justify-center bg-[var(--bg-plate)] p-6 text-center font-mono text-xs text-[var(--accent-vermilion)]">
            {error}
          </div>
        )}
      </div>

      <div className="flex items-center gap-3 border-t border-[var(--rule-hairline)] px-3.5 py-2 font-mono text-[11px] text-[var(--ink-secondary)]">
        <span>Cp = {cpBounds[0].toFixed(2)}</span>
        <div
          className="h-2 flex-1 rounded-[1px]"
          style={{
            background: 'linear-gradient(90deg, #2166ac 0%, #f7f7f7 50%, #b2182b 100%)',
          }}
        />
        <span>Cp = +{cpBounds[1].toFixed(2)}</span>
      </div>
    </div>
  );
};
