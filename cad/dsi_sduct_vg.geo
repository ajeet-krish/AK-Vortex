SetFactory("OpenCASCADE");

// Supersonic Diverterless Supersonic Inlet (DSI) + S-Duct Diffuser with 4 Vortex Generators
// Domain: 2.4 x 1.0 x 1.0 (x in [0.42, 1.65], cz = 0.50)

cz = 0.50;
r_in = 0.135;
r_out = 0.185;
n_sec = 7;

For k In {0:n_sec-1}
  t = k / (n_sec - 1.0);
  x = 0.65 + t * 1.00;
  yc = 0.38 + 0.10 * (1.0 - Cos(Pi * t));
  w_out[k] = newl;
  Circle(w_out[k]) = {x, yc, cz, r_out};
  Rotate {{0, 1, 0}, {x, yc, cz}, Pi / 2.0} { Curve{w_out[k]}; }
EndFor

For k In {0:n_sec-1}
  t = k / (n_sec - 1.0);
  x = 0.64 + t * 1.02;
  t_clamped = (x - 0.65) / 1.00;
  If (t_clamped < 0.0)
    t_clamped = 0.0;
  EndIf
  If (t_clamped > 1.0)
    t_clamped = 1.0;
  EndIf
  yc = 0.38 + 0.10 * (1.0 - Cos(Pi * t_clamped));
  w_in[k] = newl;
  Circle(w_in[k]) = {x, yc, cz, r_in};
  Rotate {{0, 1, 0}, {x, yc, cz}, Pi / 2.0} { Curve{w_in[k]}; }
EndFor

For k In {0:n_sec-1}
  wl_out[k] = newll; Curve Loop(wl_out[k]) = {w_out[k]};
  wl_in[k]  = newll; Curve Loop(wl_in[k])  = {w_in[k]};
EndFor

v_outer = newv; ThruSections(v_outer) = {wl_out[0], wl_out[1], wl_out[2], wl_out[3], wl_out[4], wl_out[5], wl_out[6]};
v_inner = newv; ThruSections(v_inner) = {wl_in[0],  wl_in[1],  wl_in[2],  wl_in[3],  wl_in[4],  wl_in[5],  wl_in[6]};

v_duct = newv;
BooleanDifference(v_duct) = { Volume{v_outer}; Delete; }{ Volume{v_inner}; Delete; };

v_bump = newv;
Sphere(v_bump) = {0.56, 0.23, cz, 0.10};
Dilate {{0.56, 0.23, cz}, {1.40, 0.65, 1.10}} { Volume{v_bump}; }

// 4 angled internal vortex-generator vanes along lower curved bend (x in [0.92, 1.14])
ym = 0.38 + 0.10 * (1.0 - Cos(Pi * (1.03 - 0.65)));
y_bot = ym - r_in - 0.015;
h_vg = 0.057;

z_offs[] = {-0.065, -0.025, 0.025, 0.065};
yaws[]   = { 16.0,   14.0, -14.0, -16.0};
For i In {0:3}
  vg[i] = newv;
  Box(vg[i]) = {0.92, y_bot, cz + z_offs[i] - 0.012, 0.22, h_vg, 0.024};
  Rotate {{0, 1, 0}, {1.03, y_bot, cz + z_offs[i]}, yaws[i] * Pi / 180.0} { Volume{vg[i]}; }
EndFor

BooleanUnion(100) = { Volume{v_duct}; Delete; }{ Volume{v_bump, vg[0], vg[1], vg[2], vg[3]}; Delete; };

Mesh.CharacteristicLengthMin = 0.008;
Mesh.CharacteristicLengthMax = 0.022;
Mesh.CharacteristicLengthFromCurvature = 16;
