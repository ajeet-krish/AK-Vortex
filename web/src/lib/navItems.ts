export interface NavEntry {
  chapter: string;
  path: string;
  label: string;
  group: 'Introduction' | '3D Hardware Case Studies' | 'Benchmarks & Verification';
  keywords: string;
  summary: string;
}

export const NAV_ITEMS: NavEntry[] = [
  {
    chapter: '00',
    path: '/',
    label: 'Overview & Architecture',
    group: 'Introduction',
    keywords: 'home overview rust wgpu metal lbm fvm architecture fsi crucible',
    summary: 'Pure-Rust GPU 2D/3D CFD architecture, hardware index, and FSI roadmap',
  },
  {
    chapter: '01',
    path: '/reentry-capsule',
    label: 'Supersonic Blunt Re-entry Capsule (Ma=3.0)',
    group: '3D Hardware Case Studies',
    keywords: 'space reentry capsule rcs pods bow shock schlieren billig fsi crucible ma 3.0',
    summary: 'Blunt heatshield + 4 RCS pods at AoA 0 vs 15 deg + CrucibleFEA FSI handoff',
  },
  {
    chapter: '02',
    path: '/dsi-sduct',
    label: 'Supersonic DSI & S-Duct Fighter Intake',
    group: '3D Hardware Case Studies',
    keywords: 'aerospace dsi s-duct intake vortex generator aip distortion ma 1.6 fvm',
    summary: '3D DSI bump + S-duct diffuser comparing baseline vs. 4 vortex generators (Ma=1.6)',
  },
  {
    chapter: '03',
    path: '/venturi-diffuser',
    label: 'Formula Underbody Venturi & Diffuser',
    group: '3D Hardware Case Studies',
    keywords: 'automotive motorsport f1 venturi tunnel diffuser strakes ground effect downforce',
    summary: 'Ground-effect Venturi tunnel + 15 deg straked diffuser vs. flat floor (224x88x88)',
  },
  {
    chapter: '04',
    path: '/tesla-valve',
    label: '3D Multi-Stage Tesla Valve Diode',
    group: '3D Hardware Case Studies',
    keywords: 'mechanical fluidic diode tesla valve forward reverse diodicity pressure drop',
    summary: '3-stage no-moving-parts fluidic diode in forward vs. reverse flow (224x88x64)',
  },
  {
    chapter: '05',
    path: '/uav-wing',
    label: '3D Swept UAV Wing with Winglet',
    group: '3D Hardware Case Studies',
    keywords: 'aerospace uav naca 2412 winglet lift drag cd 0.7447 cl 2.3978 lbm',
    summary: 'Swept, tapered NACA 2412 wing at 6 deg AoA (224x88x96 Metal GPU)',
  },
  {
    chapter: '06',
    path: '/rear-wing-drs',
    label: 'Motorsport Rear Wing & DRS Flap',
    group: '3D Hardware Case Studies',
    keywords: 'motorsport f1 rear wing drs downforce closed open -2.5445 -1.8929',
    summary: 'Dual-element inverted wing comparing DRS Closed vs. DRS Open (224x88x88)',
  },
  {
    chapter: '07',
    path: '/ducted-fan',
    label: '3D Ducted Fan Shroud & Stators',
    group: '3D Hardware Case Studies',
    keywords: 'turbomachinery propulsor ducted fan bellmouth shroud stator struts',
    summary: 'Axisymmetric bellmouth shroud, center hub, and 4 radial stator struts',
  },
  {
    chapter: '08',
    path: '/finned-actuator',
    label: '3D Finned Robotics Actuator Housing',
    group: '3D Hardware Case Studies',
    keywords: 'robotics cooling thermal finned actuator housing crossflow cd 1.8313',
    summary: 'Cylindrical robot joint actuator with 6 radial cooling fins in crossflow',
  },
  {
    chapter: '09',
    path: '/grid-fin',
    label: 'Supersonic Titanium Grid Fin (Ma=2.5)',
    group: '3D Hardware Case Studies',
    keywords: 'supersonic compressible fvm hllc muscl titanium grid fin bow shock ma 2.5',
    summary: '9-cell aerospace lattice fin in Mach 2.5 flow via HLLC + MUSCL Euler',
  },
  {
    chapter: '10',
    path: '/rocket-injector',
    label: 'Liquid Rocket Injector Manifold & Faceplate',
    group: '3D Hardware Case Studies',
    keywords: 'rocket injector manifold baffle 49 orifice faceplate fsi crucible cold flow water lbm',
    summary: 'Baffled vs. unbaffled 49-port injector on 256x248x248 Metal GPU + CrucibleFEA FSI',
  },
  {
    chapter: '11',
    path: '/gt-wing-fsi',
    label: 'GT Swan-Neck Rear Wing (One-Way FSI)',
    group: '3D Hardware Case Studies',
    keywords: 'gt wing swan neck fsi cruciblefea gurney flap downforce pylon stress lbm',
    summary: '4-variant GT rear wing coupled LBM-LES + Crucible-FEA Tet10 trade study at 200 km/h',
  },
  {
    chapter: '12',
    path: '/benchmarks-2d',
    label: '2D Incompressible Benchmarks',
    group: 'Benchmarks & Verification',
    keywords: '2d ghia cavity mei cylinder armaly step orifice plate validation',
    summary: 'Ghia cavity Re=100/400 overlays, Von Karman cylinder, Armaly step, ISO orifice',
  },
  {
    chapter: '13',
    path: '/benchmarks-3d',
    label: '3D Incompressible Benchmarks',
    group: 'Benchmarks & Verification',
    keywords: '3d cubic cavity sphere drag stl ahmed body 25 deg wake',
    summary: '3D cubic cavity, STL sphere drag, and 25 deg slant Ahmed body with 3D viewers',
  },
  {
    chapter: '14',
    path: '/benchmarks-compressible',
    label: '3D Compressible Benchmarks & Scorecard',
    group: 'Benchmarks & Verification',
    keywords: 'sod shock tube exact riemann bow shock ma 2.0 vv scorecard',
    summary: 'Sod shock tube exact Riemann overlay, Ma=2.0 bow shock, and V&V scorecard',
  },
];
