SetFactory("OpenCASCADE");

// Supersonic Blunt Spherical-Segment Re-entry Capsule (AoA = 15 deg pitch-up)
// Domain: 2.4 x 1.0 x 1.0 (axis along X at y = 0.50, z = 0.50)

cy = 0.50;
cz = 0.50;

p_nose   = newp; Point(p_nose)   = {0.650, cy,         cz};
p_center = newp; Point(p_center) = {0.925, cy,         cz};
p_hs_end = newp; Point(p_hs_end) = {0.760, cy + 0.220, cz};
p_sh1    = newp; Point(p_sh1)    = {0.785, cy + 0.224, cz};
p_sh2    = newp; Point(p_sh2)    = {0.815, cy + 0.215, cz};
p_cone1  = newp; Point(p_cone1)  = {0.990, cy + 0.155, cz};
p_cone2  = newp; Point(p_cone2)  = {1.180, cy + 0.088, cz};
p_aft1   = newp; Point(p_aft1)   = {1.180, cy + 0.085, cz};
p_aft2   = newp; Point(p_aft2)   = {1.260, cy + 0.085, cz};
p_aft_ax = newp; Point(p_aft_ax) = {1.260, cy,         cz};

c_hs   = newl; Circle(c_hs)   = {p_nose, p_center, p_hs_end};
c_sh   = newl; Spline(c_sh)   = {p_hs_end, p_sh1, p_sh2};
c_cone = newl; Line(c_cone)   = {p_sh2, p_cone1};
c_c2   = newl; Line(c_c2)     = {p_cone1, p_cone2};
c_a1   = newl; Line(c_a1)     = {p_cone2, p_aft1};
c_a2   = newl; Line(c_a2)     = {p_aft1, p_aft2};
c_a3   = newl; Line(c_a3)     = {p_aft2, p_aft_ax};
c_axis = newl; Line(c_axis)   = {p_aft_ax, p_nose};

cl = newll; Curve Loop(cl) = {c_hs, c_sh, c_cone, c_c2, c_a1, c_a2, c_a3, c_axis};
s_mer = news; Plane Surface(s_mer) = {cl};

cap_vol[] = Extrude {{1, 0, 0}, {0, cy, cz}, 2*Pi} {
  Surface{s_mer};
};

r_pod = 0.155;
For i In {0:3}
  ang = (45.0 + 90.0 * i) * Pi / 180.0;
  py = cy + r_pod * Cos(ang);
  pz = cz + r_pod * Sin(ang);
  pod[i] = newv;
  Box(pod[i]) = {0.95, py - 0.030, pz - 0.030, 0.18, 0.060, 0.060};
EndFor

BooleanUnion(100) = { Volume{cap_vol[1]}; Delete; }{ Volume{pod[0], pod[1], pod[2], pod[3]}; Delete; };

// Pitch nose UP (+Y for dx < 0) by 15 deg about (0.95, 0.50, 0.50)
Rotate {{0, 0, 1}, {0.95, cy, cz}, -15.0 * Pi / 180.0} {
  Volume{100};
}

Mesh.CharacteristicLengthMin = 0.008;
Mesh.CharacteristicLengthMax = 0.022;
Mesh.CharacteristicLengthFromCurvature = 16;
