import React, { useEffect, useRef, useState } from 'react';
import * as THREE from 'three';
import { OrbitControls } from 'three/examples/jsm/controls/OrbitControls.js';
import { Camera, Grid, Layers, Maximize2, Minimize2, RefreshCw, RotateCcw, Wind } from 'lucide-react';

export interface ViewerDatasetOption {
  label: string;
  url: string;
}

interface MeshDataset {
  case_id: string;
  name: string;
  is_compressible?: boolean;
  bounds: { lx: number; ly: number; lz: number };
  meta: {
    grid?: string;
    cd?: number;
    cl?: number;
    triangles?: number;
    surface_faces?: number;
  };
  vertices: [number, number, number][];
  triangles: number[];
  edges: number[];
  fields: {
    cp: number[];
    pressure: number[];
    speed: number[];
  };
  slice: {
    nx: number;
    ny: number;
    lx: number;
    ly: number;
    z: number;
    speed: number[];
    cp: number[];
    solid: number[];
  };
  streamlines: { pts: [number, number, number][]; val: number[] }[];
}

type FieldChoice = 'cp' | 'pressure' | 'speed';
type ColormapChoice = 'RdBu_r' | 'turbo' | 'jet' | 'inferno';

function sampleColormap(tRaw: number, cmap: ColormapChoice): [number, number, number] {
  const t = Math.max(0, Math.min(1, tRaw));
  if (cmap === 'RdBu_r') {
    if (t < 0.5) {
      const k = t * 2.0;
      return [0.13 + k * 0.84, 0.4 + k * 0.57, 0.67 + k * 0.3];
    }
    const k = (t - 0.5) * 2.0;
    return [0.97 - k * 0.27, 0.97 - k * 0.88, 0.97 - k * 0.8];
  }
  if (cmap === 'jet') {
    const r = Math.max(0, Math.min(1, 1.5 - Math.abs(4 * t - 3)));
    const g = Math.max(0, Math.min(1, 1.5 - Math.abs(4 * t - 2)));
    const b = Math.max(0, Math.min(1, 1.5 - Math.abs(4 * t - 1)));
    return [r, g, b];
  }
  if (cmap === 'inferno') {
    const r = Math.min(1, Math.pow(t, 0.65) * 1.15);
    const g = Math.max(0, Math.min(1, (t - 0.25) * 1.25));
    const b = Math.max(0, Math.min(1, Math.sin(t * Math.PI) * 0.65 + (t > 0.85 ? (t - 0.85) * 5 : 0)));
    return [r, g, b];
  }
  // turbo approximation
  const r = Math.max(0, Math.min(1, 0.19 + 2.4 * t - 2.3 * t * t + 0.6 * Math.sin(t * 4.5)));
  const g = Math.max(0, Math.min(1, Math.sin(t * Math.PI) * 0.95));
  const b = Math.max(0, Math.min(1, 0.9 - 1.5 * Math.pow(t - 0.2, 2)));
  return [r, g, b];
}

function colormapGradient(cmap: ColormapChoice): string {
  const stops = [0, 0.25, 0.5, 0.75, 1].map((t) => {
    const [r, g, b] = sampleColormap(t, cmap);
    return `rgb(${Math.round(r * 255)}, ${Math.round(g * 255)}, ${Math.round(b * 255)}) ${t * 100}%`;
  });
  return `linear-gradient(90deg, ${stops.join(', ')})`;
}

export const CfdViewport: React.FC<{
  url: string;
  options?: ViewerDatasetOption[];
  figureNumber?: string;
  caption?: string;
  defaultField?: FieldChoice;
  defaultColormap?: ColormapChoice;
}> = ({
  url,
  options,
  figureNumber,
  caption,
  defaultField = 'speed',
  defaultColormap,
}) => {
  const shellRef = useRef<HTMLDivElement | null>(null);
  const canvasHostRef = useRef<HTMLDivElement | null>(null);
  const rendererRef = useRef<THREE.WebGLRenderer | null>(null);
  const sceneRef = useRef<THREE.Scene | null>(null);
  const cameraRef = useRef<THREE.PerspectiveCamera | null>(null);
  const controlsRef = useRef<OrbitControls | null>(null);
  const rootGroupRef = useRef<THREE.Group | null>(null);

  const [activeUrl, setActiveUrl] = useState(url);
  const [dataset, setDataset] = useState<MeshDataset | null>(null);
  const [field, setField] = useState<FieldChoice>(defaultField);
  const [cmap, setCmap] = useState<ColormapChoice>(defaultColormap ?? 'turbo');
  const [showSolid, setShowSolid] = useState(true);
  const [showWire, setShowWire] = useState(true);
  const [showSlice, setShowSlice] = useState(true);
  const [showStreams, setShowStreams] = useState(true);
  const [autoRotate, setAutoRotate] = useState(true);
  const [fullscreen, setFullscreen] = useState(false);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);
  const [boundsLabel, setBoundsLabel] = useState<[string, string]>(['-1.00', '+1.00']);

  useEffect(() => {
    setActiveUrl(url);
  }, [url]);

  useEffect(() => {
    const el = canvasHostRef.current;
    if (!el) return;

    let renderer: THREE.WebGLRenderer;
    try {
      renderer = new THREE.WebGLRenderer({ antialias: true, alpha: true, preserveDrawingBuffer: true });
    } catch {
      setError('WebGL is unavailable in this browser context.');
      setLoading(false);
      return;
    }
    rendererRef.current = renderer;

    const w = el.clientWidth || 760;
    const h = el.clientHeight || 460;
    const scene = new THREE.Scene();
    sceneRef.current = scene;

    const camera = new THREE.PerspectiveCamera(40, w / h, 0.01, 50);
    camera.position.set(1.25, 0.7, 1.35);
    cameraRef.current = camera;

    scene.add(new THREE.AmbientLight(0xffffff, 0.72));
    const dir1 = new THREE.DirectionalLight(0xffffff, 0.85);
    dir1.position.set(2.5, 4.0, 3.0);
    scene.add(dir1);
    const dir2 = new THREE.DirectionalLight(0xdbeafe, 0.4);
    dir2.position.set(-2.5, -2.0, -2.0);
    scene.add(dir2);

    const group = new THREE.Group();
    scene.add(group);
    rootGroupRef.current = group;

    renderer.setSize(w, h);
    renderer.setPixelRatio(Math.min(window.devicePixelRatio, 2));
    el.innerHTML = '';
    el.appendChild(renderer.domElement);

    const controls = new OrbitControls(camera, renderer.domElement);
    controls.enableDamping = true;
    controls.autoRotate = autoRotate;
    controls.autoRotateSpeed = 0.8;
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
    let cancelled = false;
    setLoading(true);
    setError(null);
    fetch(activeUrl)
      .then((res) => {
        if (!res.ok) throw new Error(`HTTP ${res.status}`);
        return res.json();
      })
      .then((data: MeshDataset) => {
        if (!cancelled) {
          setDataset(data);
          if (!defaultColormap && field === 'speed') {
            setCmap(data.is_compressible ? 'inferno' : 'turbo');
          }
          setLoading(false);
        }
      })
      .catch((e) => {
        if (!cancelled) {
          setError(`Failed to load 3D mesh dataset (${String(e)}).`);
          setLoading(false);
        }
      });
    return () => {
      cancelled = true;
    };
  }, [activeUrl]);

  useEffect(() => {
    const group = rootGroupRef.current;
    if (!group || !dataset) return;

    // Dispose previous children
    while (group.children.length > 0) {
      const child = group.children.pop()!;
      child.traverse((obj) => {
        const m = obj as THREE.Mesh;
        if (m.geometry) m.geometry.dispose();
        if (m.material) {
          if (Array.isArray(m.material)) m.material.forEach((mm) => mm.dispose());
          else m.material.dispose();
        }
      });
    }

    const { lx, ly, lz } = dataset.bounds;
    const cx = lx * 0.45;
    const cy = ly * 0.5;
    const cz = lz * 0.5;
    const scale = 1.4 / Math.max(lx, ly, lz);

    const toLocal = (x: number, y: number, z: number): [number, number, number] => [
      (x - cx) * scale,
      (y - cy) * scale,
      (z - cz) * scale,
    ];

    const fieldArr = dataset.fields[field];
    let fMin = Infinity;
    let fMax = -Infinity;
    for (const v of fieldArr) {
      if (v < fMin) fMin = v;
      if (v > fMax) fMax = v;
    }
    if (!Number.isFinite(fMin)) {
      fMin = -1;
      fMax = 1;
    }
    if (field === 'cp') {
      const half = Math.max(Math.abs(fMin), Math.abs(fMax), 0.5);
      fMin = -half;
      fMax = half;
    }
    const span = Math.max(fMax - fMin, 1e-6);
    setBoundsLabel([fMin.toFixed(2), fMax.toFixed(2)]);

    // 1. Solid Shaded Triangulated STL Mesh
    if (showSolid) {
      const nVerts = dataset.vertices.length;
      const positions = new Float32Array(nVerts * 3);
      const colors = new Float32Array(nVerts * 3);
      for (let i = 0; i < nVerts; i++) {
        const [px, py, pz] = toLocal(
          dataset.vertices[i][0],
          dataset.vertices[i][1],
          dataset.vertices[i][2]
        );
        positions[i * 3] = px;
        positions[i * 3 + 1] = py;
        positions[i * 3 + 2] = pz;
        const t = (fieldArr[i] - fMin) / span;
        const [r, g, b] = sampleColormap(t, cmap);
        colors[i * 3] = r;
        colors[i * 3 + 1] = g;
        colors[i * 3 + 2] = b;
      }

      const geom = new THREE.BufferGeometry();
      geom.setAttribute('position', new THREE.BufferAttribute(positions, 3));
      geom.setAttribute('color', new THREE.BufferAttribute(colors, 3));
      geom.setIndex(dataset.triangles);
      geom.computeVertexNormals();

      const mat = new THREE.MeshStandardMaterial({
        vertexColors: true,
        roughness: 0.52,
        metalness: 0.08,
        side: THREE.DoubleSide,
      });
      group.add(new THREE.Mesh(geom, mat));
    }

    // 2. Wireframe Mesh Edges
    if (showWire && dataset.edges.length > 0) {
      const edgePos = new Float32Array(dataset.edges.length * 3);
      for (let i = 0; i < dataset.edges.length; i++) {
        const v = dataset.vertices[dataset.edges[i]];
        const [px, py, pz] = toLocal(v[0], v[1], v[2]);
        edgePos[i * 3] = px;
        edgePos[i * 3 + 1] = py;
        edgePos[i * 3 + 2] = pz;
      }
      const wGeom = new THREE.BufferGeometry();
      wGeom.setAttribute('position', new THREE.BufferAttribute(edgePos, 3));
      const wMat = new THREE.LineBasicMaterial({
        color: 0x141413,
        transparent: true,
        opacity: 0.28,
      });
      group.add(new THREE.LineSegments(wGeom, wMat));
    }

    // 3. Mid-Plane Flow Field Slice
    if (showSlice && dataset.slice) {
      const sl = dataset.slice;
      const texData = new Uint8Array(sl.nx * sl.ny * 4);
      const slVals = field === 'cp' ? sl.cp : sl.speed;
      let sMin = field === 'cp' ? -1.5 : 0.0;
      let sMax = field === 'cp' ? 1.5 : dataset.is_compressible ? 2.6 : 1.5;
      const sSpan = Math.max(sMax - sMin, 1e-6);

      for (let i = 0; i < sl.nx * sl.ny; i++) {
        if (sl.solid[i] > 0) {
          texData[i * 4] = 24;
          texData[i * 4 + 1] = 26;
          texData[i * 4 + 2] = 31;
          texData[i * 4 + 3] = 0;
        } else {
          const [r, g, b] = sampleColormap((slVals[i] - sMin) / sSpan, cmap);
          texData[i * 4] = Math.round(r * 255);
          texData[i * 4 + 1] = Math.round(g * 255);
          texData[i * 4 + 2] = Math.round(b * 255);
          texData[i * 4 + 3] = 175;
        }
      }
      const tex = new THREE.DataTexture(texData, sl.nx, sl.ny, THREE.RGBAFormat);
      tex.magFilter = THREE.LinearFilter;
      tex.minFilter = THREE.LinearFilter;
      tex.needsUpdate = true;

      const planeGeo = new THREE.PlaneGeometry(sl.lx * scale, sl.ly * scale);
      const planeMat = new THREE.MeshBasicMaterial({
        map: tex,
        transparent: true,
        side: THREE.DoubleSide,
        depthWrite: false,
      });
      const plane = new THREE.Mesh(planeGeo, planeMat);
      const [sx, sy, sz] = toLocal(sl.lx * 0.5, sl.ly * 0.5, sl.z);
      plane.position.set(sx, sy, sz);
      group.add(plane);
    }

    // 4. 3D RK4 Streamlines
    if (showStreams && dataset.streamlines) {
      const sMaxVal = dataset.is_compressible ? 2.6 : 1.5;
      for (const line of dataset.streamlines) {
        const n = line.pts.length;
        const pos = new Float32Array(n * 3);
        const col = new Float32Array(n * 3);
        for (let i = 0; i < n; i++) {
          const [px, py, pz] = toLocal(line.pts[i][0], line.pts[i][1], line.pts[i][2]);
          pos[i * 3] = px;
          pos[i * 3 + 1] = py;
          pos[i * 3 + 2] = pz;
          const [r, g, b] = sampleColormap(line.val[i] / sMaxVal, cmap === 'RdBu_r' ? 'turbo' : cmap);
          col[i * 3] = r;
          col[i * 3 + 1] = g;
          col[i * 3 + 2] = b;
        }
        const lGeo = new THREE.BufferGeometry();
        lGeo.setAttribute('position', new THREE.BufferAttribute(pos, 3));
        lGeo.setAttribute('color', new THREE.BufferAttribute(col, 3));
        const lMat = new THREE.LineBasicMaterial({
          vertexColors: true,
          transparent: true,
          opacity: 0.85,
        });
        group.add(new THREE.Line(lGeo, lMat));
      }
    }

    // 5. Freestream +X Direction Arrow
    const arrowOrigin = new THREE.Vector3(-0.72, 0.24, 0.0);
    const arrowDir = new THREE.Vector3(1, 0, 0);
    const arrow = new THREE.ArrowHelper(arrowDir, arrowOrigin, 0.24, 0x1b4965, 0.06, 0.035);
    group.add(arrow);
  }, [dataset, field, cmap, showSolid, showWire, showSlice, showStreams]);

  const resetView = () => {
    if (cameraRef.current && controlsRef.current) {
      cameraRef.current.position.set(1.25, 0.7, 1.35);
      controlsRef.current.target.set(0, 0, 0);
      controlsRef.current.update();
    }
  };

  const capturePng = () => {
    const r = rendererRef.current;
    if (!r) return;
    const link = document.createElement('a');
    link.download = `${dataset?.case_id || 'ak_vortex'}_3d.png`;
    link.href = r.domElement.toDataURL('image/png');
    link.click();
  };

  return (
    <figure
      ref={shellRef}
      className={`rounded-[2px] border border-[var(--rule-hairline)] bg-[var(--bg-plate)] overflow-hidden ${
        fullscreen ? 'fixed inset-4 z-50 flex flex-col' : ''
      }`}
    >
      <div className="flex flex-wrap items-center justify-between gap-2 border-b border-[var(--rule-hairline)] bg-[var(--bg-tint)] px-3 py-2">
        <div className="font-mono text-[11px] font-medium text-[var(--ink-primary)] truncate">
          {dataset
            ? `${dataset.name} | ${dataset.meta.grid} | ${dataset.meta.triangles?.toLocaleString()} tris`
            : 'Loading 3D CFD Scene...'}
        </div>

        <div className="flex flex-wrap items-center gap-1.5">
          {options &&
            options.map((opt) => (
              <button
                key={opt.url}
                type="button"
                onClick={() => setActiveUrl(opt.url)}
                className={`rounded-[2px] border px-2 py-1 font-mono text-[10px] transition ${
                  activeUrl === opt.url
                    ? 'border-[var(--accent-blueprint)] bg-[var(--accent-blueprint)] text-white'
                    : 'border-[var(--rule-hairline)] bg-[var(--bg-plate)] text-[var(--ink-primary)]'
                }`}
              >
                {opt.label}
              </button>
            ))}

          <select
            aria-label="Select field"
            value={field}
            onChange={(e) => {
              const nextField = e.target.value as FieldChoice;
              setField(nextField);
              if (nextField === 'cp') setCmap('RdBu_r');
              else if (nextField === 'speed') setCmap(dataset?.is_compressible ? 'inferno' : 'turbo');
            }}
            className="rounded-[2px] border border-[var(--rule-hairline)] bg-[var(--bg-plate)] px-2 py-1 font-mono text-[10px] text-[var(--ink-primary)]"
          >
            <option value="speed">{dataset?.is_compressible ? 'Local Mach' : 'Flow Speed'}</option>
            <option value="cp">Surface Cp</option>
            <option value="pressure">Static Pressure</option>
          </select>

          <select
            aria-label="Select colormap"
            value={cmap}
            onChange={(e) => setCmap(e.target.value as ColormapChoice)}
            className="rounded-[2px] border border-[var(--rule-hairline)] bg-[var(--bg-plate)] px-2 py-1 font-mono text-[10px] text-[var(--ink-primary)]"
          >
            <option value="RdBu_r">RdBu_r</option>
            <option value="turbo">turbo</option>
            <option value="jet">jet</option>
            <option value="inferno">inferno</option>
          </select>

          {[
            { label: 'Solid', active: showSolid, toggle: () => setShowSolid((s) => !s), icon: null },
            { label: 'Mesh', active: showWire, toggle: () => setShowWire((s) => !s), icon: Grid },
            { label: 'Slice', active: showSlice, toggle: () => setShowSlice((s) => !s), icon: Layers },
            { label: 'Streams', active: showStreams, toggle: () => setShowStreams((s) => !s), icon: Wind },
          ].map((btn) => {
            const Icon = btn.icon;
            return (
              <button
                key={btn.label}
                type="button"
                onClick={btn.toggle}
                className={`inline-flex items-center gap-1 rounded-[2px] border px-2 py-1 font-mono text-[10px] transition ${
                  btn.active
                    ? 'border-[var(--accent-blueprint)] bg-[var(--accent-blueprint)] text-white'
                    : 'border-[var(--rule-hairline)] bg-[var(--bg-plate)] text-[var(--ink-secondary)]'
                }`}
              >
                {Icon && <Icon className="h-3 w-3" strokeWidth={1.5} />}
                <span>{btn.label}</span>
              </button>
            );
          })}

          <button
            type="button"
            onClick={() => setAutoRotate((r) => !r)}
            className={`inline-flex items-center gap-1 rounded-[2px] border px-2 py-1 font-mono text-[10px] ${
              autoRotate
                ? 'border-[var(--accent-blueprint)] bg-[var(--accent-blueprint)] text-white'
                : 'border-[var(--rule-hairline)] bg-[var(--bg-plate)] text-[var(--ink-primary)]'
            }`}
          >
            <RefreshCw className="h-3 w-3" strokeWidth={1.5} />
          </button>

          <button
            type="button"
            onClick={resetView}
            title="Reset camera"
            className="inline-flex items-center rounded-[2px] border border-[var(--rule-hairline)] bg-[var(--bg-plate)] p-1 text-[var(--ink-primary)]"
          >
            <RotateCcw className="h-3 w-3" strokeWidth={1.5} />
          </button>

          <button
            type="button"
            onClick={capturePng}
            title="Save PNG"
            className="inline-flex items-center rounded-[2px] border border-[var(--rule-hairline)] bg-[var(--bg-plate)] p-1 text-[var(--ink-primary)]"
          >
            <Camera className="h-3 w-3" strokeWidth={1.5} />
          </button>

          <button
            type="button"
            onClick={() => setFullscreen((f) => !f)}
            title="Toggle fullscreen"
            className="inline-flex items-center rounded-[2px] border border-[var(--rule-hairline)] bg-[var(--bg-plate)] p-1 text-[var(--ink-primary)]"
          >
            {fullscreen ? <Minimize2 className="h-3 w-3" strokeWidth={1.5} /> : <Maximize2 className="h-3 w-3" strokeWidth={1.5} />}
          </button>
        </div>
      </div>

      <div className={`relative w-full ${fullscreen ? 'flex-1' : 'h-[430px] sm:h-[490px]'}`}>
        <div ref={canvasHostRef} className="h-full w-full" />
        {loading && (
          <div className="absolute inset-0 flex items-center justify-center bg-[var(--bg-plate)]/80 font-mono text-xs text-[var(--ink-muted)]">
            Loading 3D STL mesh, flow slice &amp; streamlines...
          </div>
        )}
        {error && (
          <div className="absolute inset-0 flex items-center justify-center bg-[var(--bg-plate)] p-6 text-center font-mono text-xs text-[var(--accent-vermilion)]">
            {error}
          </div>
        )}
      </div>

      <div className="flex items-center gap-3 border-t border-[var(--rule-hairline)] bg-[var(--bg-tint)]/40 px-3.5 py-2 font-mono text-[11px] text-[var(--ink-secondary)]">
        <span className="uppercase tracking-wider text-[10px] text-[var(--ink-muted)] shrink-0">
          {field === 'speed' ? (dataset?.is_compressible ? 'Mach' : '|V|/U_inf') : field === 'cp' ? 'Cp' : 'P'}
        </span>
        <span className="tabular-nums">{boundsLabel[0]}</span>
        <div className="h-2 flex-1 rounded-[1px] border border-[var(--rule-hairline)]" style={{ background: colormapGradient(cmap) }} />
        <span className="tabular-nums">{boundsLabel[1]}</span>
      </div>

      {caption && (
        <figcaption className="border-t border-[var(--rule-hairline)] px-3.5 py-2.5 text-xs text-[var(--ink-secondary)]">
          {figureNumber && <span className="font-mono font-semibold text-[var(--ink-primary)] mr-2">{figureNumber}</span>}
          {caption}
        </figcaption>
      )}
    </figure>
  );
};
