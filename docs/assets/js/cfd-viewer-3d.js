import * as THREE from 'https://unpkg.com/three@0.160.0/build/three.module.js';
import { OrbitControls } from 'https://unpkg.com/three@0.160.0/examples/jsm/controls/OrbitControls.js';

function cpToRgb(cp, minCp, maxCp) {
  const half = Math.max(Math.abs(minCp), Math.abs(maxCp), 0.5);
  const t = Math.max(0, Math.min(1, (cp + half) / (2 * half)));
  // RdBu_r approximation: blue (#2166ac) -> light (#f7f7f7) -> red (#b2182b)
  if (t < 0.5) {
    const k = t * 2.0;
    return [
      0.13 + k * (0.97 - 0.13),
      0.40 + k * (0.97 - 0.40),
      0.67 + k * (0.97 - 0.67),
    ];
  }
  const k = (t - 0.5) * 2.0;
  return [
    0.97 + k * (0.70 - 0.97),
    0.97 + k * (0.09 - 0.97),
    0.97 + k * (0.17 - 0.97),
  ];
}

export class CfdViewer3D {
  constructor(containerEl, opts = {}) {
    this.container = containerEl;
    this.minLabel = opts.minLabel || null;
    this.maxLabel = opts.maxLabel || null;
    this.statusEl = opts.statusEl || null;
    this.autoRotate = true;

    const w = this.container.clientWidth || 720;
    const h = this.container.clientHeight || 440;

    this.scene = new THREE.Scene();
    this.camera = new THREE.PerspectiveCamera(42, w / h, 0.01, 50);
    this.camera.position.set(1.2, 0.65, 1.35);

    this.renderer = new THREE.WebGLRenderer({ antialias: true, alpha: true });
    this.renderer.setSize(w, h);
    this.renderer.setPixelRatio(Math.min(window.devicePixelRatio, 2));
    this.container.appendChild(this.renderer.domElement);

    this.controls = new OrbitControls(this.camera, this.renderer.domElement);
    this.controls.enableDamping = true;
    this.controls.autoRotate = this.autoRotate;
    this.controls.autoRotateSpeed = 1.1;

    this.pointsObj = null;
    this.defaultCamPos = new THREE.Vector3(1.2, 0.65, 1.35);

    window.addEventListener('resize', () => this.onResize());
    this.animate();
  }

  onResize() {
    const w = this.container.clientWidth;
    const h = this.container.clientHeight;
    if (!w || !h) return;
    this.camera.aspect = w / h;
    this.camera.updateProjectionMatrix();
    this.renderer.setSize(w, h);
  }

  setAutoRotate(enabled) {
    this.autoRotate = enabled;
    this.controls.autoRotate = enabled;
  }

  resetView() {
    this.camera.position.copy(this.defaultCamPos);
    this.controls.target.set(0, 0, 0);
    this.controls.update();
  }

  async load(url) {
    if (this.statusEl) this.statusEl.textContent = 'Loading 3D surface Cp...';
    const res = await fetch(url);
    if (!res.ok) throw new Error(`Failed to fetch ${url}`);
    const data = await res.json();

    if (this.pointsObj) {
      this.scene.remove(this.pointsObj);
      this.pointsObj.geometry.dispose();
      this.pointsObj.material.dispose();
    }

    const pts = data.points;
    const cps = data.cp;
    const [cpMin, cpMax] = data.cp_range || [-1.0, 1.0];

    let cx = 0, cy = 0, cz = 0;
    for (const p of pts) {
      cx += p[0];
      cy += p[1];
      cz += p[2];
    }
    const n = pts.length || 1;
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
      size: 0.036,
      vertexColors: true,
      sizeAttenuation: true,
    });

    this.pointsObj = new THREE.Points(geom, mat);
    this.scene.add(this.pointsObj);

    const half = Math.max(Math.abs(cpMin), Math.abs(cpMax), 0.5);
    if (this.minLabel) this.minLabel.textContent = `Cp = -${half.toFixed(2)}`;
    if (this.maxLabel) this.maxLabel.textContent = `Cp = +${half.toFixed(2)}`;
    if (this.statusEl) {
      const m = data.meta || {};
      this.statusEl.textContent = `${data.name} | ${m.grid || ''} | Cd=${m.cd} Cl=${m.cl}`;
    }
  }

  animate() {
    requestAnimationFrame(() => this.animate());
    this.controls.update();
    this.renderer.render(this.scene, this.camera);
  }
}

export function initThemeToggle(btnEl) {
  const root = document.documentElement;
  const saved = localStorage.getItem('akvortex-theme');
  if (saved === 'dark') root.classList.add('dark');

  const syncLabel = () => {
    btnEl.textContent = root.classList.contains('dark') ? 'Light Mode' : 'Dark Mode';
  };
  syncLabel();

  btnEl.addEventListener('click', () => {
    root.classList.toggle('dark');
    localStorage.setItem('akvortex-theme', root.classList.contains('dark') ? 'dark' : 'light');
    syncLabel();
  });
}
