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
    path: '/uav-wing',
    label: '3D Swept UAV Wing with Winglet',
    group: '3D Hardware Case Studies',
    keywords: 'aerospace uav naca 2412 winglet lift drag cd 0.6816 cl 0.6957 lbm',
    summary: 'Swept, tapered NACA 2412 wing at 6 deg AoA solved on Metal GPU',
  },
  {
    chapter: '02',
    path: '/rear-wing-drs',
    label: 'Motorsport Rear Wing & DRS Flap',
    group: '3D Hardware Case Studies',
    keywords: 'motorsport f1 rear wing drs downforce closed open -0.7384 -0.2531',
    summary: 'Dual-element inverted wing comparing DRS Closed vs. DRS Open downforce',
  },
  {
    chapter: '03',
    path: '/ducted-fan',
    label: '3D Ducted Fan Shroud & Stators',
    group: '3D Hardware Case Studies',
    keywords: 'turbomachinery propulsor ducted fan bellmouth shroud stator struts',
    summary: 'Axisymmetric bellmouth shroud, center hub, and 4 radial stator struts',
  },
  {
    chapter: '04',
    path: '/finned-actuator',
    label: '3D Finned Robotics Actuator Housing',
    group: '3D Hardware Case Studies',
    keywords: 'robotics cooling thermal finned actuator housing crossflow cd 1.8079',
    summary: 'Cylindrical robot joint actuator with 6 radial cooling fins in crossflow',
  },
  {
    chapter: '05',
    path: '/grid-fin',
    label: 'Supersonic Titanium Grid Fin (Ma=2.5)',
    group: '3D Hardware Case Studies',
    keywords: 'supersonic compressible fvm hllc muscl titanium grid fin bow shock ma 2.5',
    summary: '9-cell aerospace lattice fin in Mach 2.5 flow via HLLC + MUSCL Euler',
  },
  {
    chapter: '06',
    path: '/verification',
    label: 'Verification, Benchmarks & Scorecard',
    group: 'Benchmarks & Verification',
    keywords: 'vv scorecard ghia cavity mei cylinder armaly step sphere ahmed sod shock',
    summary: 'Tier 1 (2D), Tier 2 (3D LBM), and Tier 3 (3D FVM) accuracy scorecard',
  },
];
