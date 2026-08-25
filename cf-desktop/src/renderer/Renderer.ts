import { createGLContext, type GLContext } from './WebGLContext';
import { ColormapTexture, type ColormapName } from './ColormapTexture';
import { Viewport } from './Viewport';
import { ContourPass } from './passes/ContourPass';
import { ObstaclePass } from './passes/ObstaclePass';
import { QuiverPass } from './passes/QuiverPass';
import { FrameCache } from './FrameCache';
import { GLDiagnostics } from './GLDiagnostics';
import { validateFrameData, logDiagnostics } from '../utils/dataValidator';
import type { FrameData } from '../types';

export interface RenderConfig {
  field: 'velocity' | 'pressure' | 'vorticity' | 'mach' | 'temperature';
  showObstacles: boolean;
  showQuiver: boolean;
  colorRange: { min: number; max: number };
  cmap: ColormapName;
  /** Debug visualization: 0=normal, 1=raw data grayscale, 2=normalized t grayscale */
  debugMode?: number;
}

export class Renderer {
  private ctx: GLContext;
  private cmap: ColormapTexture;
  private viewport: Viewport;
  private contourPass: ContourPass;
  private obstaclePass: ObstaclePass;
  private quiverPass: QuiverPass;
  private frameCache: FrameCache;
  private glDiagnostics: GLDiagnostics;
  private nx = 0;
  private ny = 0;
  private quiverVmax = 1;
  private _lastDiagFrame = '';

  constructor(canvas: HTMLCanvasElement) {
    this.ctx = createGLContext(canvas);
    this.cmap = new ColormapTexture(this.ctx.gl);
    this.viewport = new Viewport(canvas, 100, 100);
    this.contourPass = new ContourPass(this.ctx.gl);
    this.obstaclePass = new ObstaclePass(this.ctx.gl);
    this.quiverPass = new QuiverPass(this.ctx.gl);
    this.frameCache = new FrameCache(this.ctx.gl);
    this.glDiagnostics = new GLDiagnostics(this.ctx.gl);
    this.glDiagnostics.startContextLossMonitor();
    this.glDiagnostics.logHealth();
  }

  /**
   * Upload all frames as TEXTURE_2D_ARRAY (one-time batch operation).
   * After this call, frame switching is a uniform change -- no GPU uploads.
   */
  uploadAllFrames(
    layers: Float32Array,
    nx: number,
    ny: number,
    nFrames: number,
    nChannels: number,
  ): void {
    this.nx = nx;
    this.ny = ny;
    this.frameCache.uploadAll(layers, nx, ny, nFrames, nChannels);

    // Reposition viewport to center on new grid
    this.viewport.setState({
      centerX: nx / 2,
      centerY: ny / 2,
      zoom: this.viewport.getState().zoom,
    });
  }

  /**
   * Upload frame metadata and obstacle data (called for both batch and single-frame modes).
   * In batch mode this is called once; in single-frame mode this is called per frame.
   */
  uploadFrameData(frame: FrameData): void {
    this.nx = frame.nx;
    this.ny = frame.ny;

    // Upload obstacle texture (once, not per-frame in batch mode)
    this.obstaclePass.uploadObstacle(frame.obstacle, frame.nx, frame.ny);

    // Reposition viewport to center on new grid without re-creating
    // (avoids re-attaching mouse/wheel listeners)
    this.viewport.setState({
      centerX: frame.nx / 2,
      centerY: frame.ny / 2,
      zoom: this.viewport.getState().zoom,
    });
  }

  uploadQuiver(
    u: Float32Array,
    v: Float32Array,
    obstacle: Float32Array,
    _step?: number,
  ): void {
    this.quiverPass.uploadQuiver(u, v, obstacle, this.nx, this.ny, _step);
    // Compute max velocity magnitude for arrow scaling and coloring
    let maxSpeed = 0;
    for (let i = 0; i < u.length; i++) {
      if (obstacle[i] > 0.5) continue;
      const sp = Math.sqrt(u[i] * u[i] + v[i] * v[i]);
      if (sp > maxSpeed) maxSpeed = sp;
    }
    this.quiverVmax = maxSpeed;
  }

  /**
   * Render a frame by index from the pre-uploaded TEXTURE_2D_ARRAY.
   * The frame cache must be ready (uploadAllFrames called previously).
   */
  renderFrame(
    config: RenderConfig,
    frameIndex: number,
  ): void {
    if (!this.frameCache.isReady()) return;

    const gl = this.ctx.gl;
    const cw = gl.canvas.width;
    const ch = gl.canvas.height;
    gl.viewport(0, 0, cw, ch);
    gl.clearColor(0.08, 0.09, 0.12, 1.0);
    gl.clear(gl.COLOR_BUFFER_BIT);

    this.cmap.upload(config.cmap);
    const proj = this.viewport.getProjectionMatrix();

    // Map field type to analytic colormap index: 0=jet, 1=coolwarm, 2=rdbu
    let cmapType = 0;
    if (config.field === 'pressure') cmapType = 1;
    else if (config.field === 'vorticity') cmapType = 2;

    // Bind the array texture; frame index is set by ContourPass.render()
    this.frameCache.bind(0);

    // 1. Contour (opaque background)
    this.contourPass.render(
      proj,
      cmapType,
      config.colorRange.min,
      config.colorRange.max,
      this.nx,
      this.ny,
      config.debugMode ?? 0,
      frameIndex,
    );

    this.glDiagnostics.checkGLError('contour render');

    // 2. Obstacles (semi-transparent overlay)
    if (config.showObstacles) {
      this.obstaclePass.render(proj, this.nx, this.ny);
    }

    // 3. Quiver (instanced arrow glyphs)
    if (config.showQuiver) {
      this.quiverPass.render(
        proj,
        this.cmap,
        this.nx,
        this.ny,
        this.quiverVmax,
      );
    }
  }

  /**
   * Render a single frame (legacy path for non-batch mode).
   * Uploads field data to a temporary texture and renders.
   */
  render(config: RenderConfig, frameData: FrameData): void {
    // Ensure dimensions are current (uploadFrameData may not have run yet)
    this.nx = frameData.nx;
    this.ny = frameData.ny;

    const gl = this.ctx.gl;
    const cw = gl.canvas.width;
    const ch = gl.canvas.height;
    gl.viewport(0, 0, cw, ch);
    gl.clearColor(0.08, 0.09, 0.12, 1.0);
    gl.clear(gl.COLOR_BUFFER_BIT);

    this.cmap.upload(config.cmap);
    const proj = this.viewport.getProjectionMatrix();

    // Select field data
    let fieldData: Float32Array;
    switch (config.field) {
      case 'pressure':
        fieldData = frameData.p;
        break;
      case 'vorticity':
        fieldData = frameData.omega;
        break;
      case 'mach':
        fieldData = frameData.mach;
        break;
      case 'temperature':
        fieldData = frameData.temperature;
        break;
      default: // velocity
        fieldData = frameData.velocity;
        break;
    }

    // Sanitize field data: replace NaN/Infinity with 0 to prevent shader artifacts
    const sanitizedData = new Float32Array(fieldData.length);
    for (let i = 0; i < fieldData.length; i++) {
      const v = fieldData[i];
      sanitizedData[i] = Number.isFinite(v) ? v : 0;
    }

    // Map field type to analytic colormap index: 0=jet, 1=coolwarm, 2=rdbu
    let cmapType = 0;
    if (config.field === 'pressure') cmapType = 1;
    else if (config.field === 'vorticity') cmapType = 2;

    // Build 5-channel interleaved array for legacy path (shader reads u,v,p,omega,obstacle)
    const n = this.nx * this.ny;
    const legacyLayers = new Float32Array(5 * n);
    // Channel 0: selected field (velocity/pressure/vorticity)
    legacyLayers.set(sanitizedData, 0);
    // Channels 1-3: zeros (not available in legacy mode)
    // Channel 4: obstacle
    if (frameData.obstacle) {
      legacyLayers.set(frameData.obstacle, 4 * n);
    }

    this.frameCache.uploadAll(legacyLayers, this.nx, this.ny, 1, 5);
    this.frameCache.bind(0);

    this.contourPass.render(
      proj,
      cmapType,
      config.colorRange.min,
      config.colorRange.max,
      this.nx,
      this.ny,
      config.debugMode ?? 0,
      0,
    );

    // Diagnostic: check GL error after contour render
    this.glDiagnostics.checkGLError('contour render');

    // Diagnostic: validate frame data only when grid dimensions change (not every frame)
    if (this.nx > 0 && this.ny > 0) {
      const frameKey = `${this.nx}x${this.ny}`;
      if (this._lastDiagFrame !== frameKey) {
        this._lastDiagFrame = frameKey;
        const diag = validateFrameData(frameData);
        logDiagnostics(diag);
      }
    }

    // 2. Obstacles (semi-transparent overlay)
    if (config.showObstacles) {
      this.obstaclePass.render(proj, this.nx, this.ny);
    }

    // 3. Quiver (instanced arrow glyphs)
    if (config.showQuiver) {
      this.quiverPass.render(
        proj,
        this.cmap,
        this.nx,
        this.ny,
        this.quiverVmax,
      );
    }
  }

  resize(width: number, height: number): void {
    const canvas = this.ctx.gl.canvas as HTMLCanvasElement;
    const dpr = window.devicePixelRatio || 1;
    const newW = Math.round(width * dpr);
    const newH = Math.round(height * dpr);
    if (canvas.width === newW && canvas.height === newH) return;
    // Backing store = CSS size * DPR for retina-sharp rendering
    canvas.width = newW;
    canvas.height = newH;
    // CSS size is set by FlowCanvas (style.width/height)
  }

  getViewport(): Viewport {
    return this.viewport;
  }

  getFrameCache(): FrameCache {
    return this.frameCache;
  }

  destroy(): void {
    this.contourPass.destroy();
    this.obstaclePass.destroy();
    this.quiverPass.destroy();
    this.frameCache.destroy();
    this.cmap.destroy();
    this.viewport.destroy();
  }
}
