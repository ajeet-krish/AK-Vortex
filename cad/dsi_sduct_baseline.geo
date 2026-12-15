SetFactory("OpenCASCADE");

// Supersonic Diverterless Supersonic Inlet (DSI) + S-Duct Diffuser (Baseline)
// Domain: 2.4 x 1.0 x 1.0 (x in [0.42, 1.65], cz = 0.50)

cz = 0.50;
r_in = 0.135;
r_out = 0.185;
n_sec = 7;

// Outer S-duct shell wires (x in [0.65, 1.65])
For k In {0:n_sec-1}
  t = k / (n_sec - 1.0);
  x = 0.65 + t * 1.00;
  yc = 0.38 + 0.10 * (1.0 - Cos(Pi * t));
  w_out[k] = newl;
  Circle(w_out[k]) = {x, yc, cz, r_out};
  //Rotate to align circle normal along +X (OpenCASCADE Circle is in XY plane by default)
  Rotate {{0, 1, 0}, {x, yc, cz}, Pi / 2.0} { Curve{w_out[k]}; }
EndFor

// Inner S-duct bore wires (slightly extended for clean BooleanDifference)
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

// Note: Circle creates a Curve, wrap each in a Curve Loop / Wire for ThruSections
For k In {0:n_sec-1}
  wl_out[k] = newll; Curve Loop(wl_out[k]) = {w_out[k]};
  wl_in[k]  = newll; Curve Loop(wl_in[k])  = {w_in[k]};
EndFor

v_outer = newv; ThruSections(v_outer) = {wl_out[0], wl_out[1], wl_out[2], wl_out[3], wl_out[4], wl_out[5], wl_out[6]};
v_inner = newv; ThruSections(v_inner) = {wl_in[0],  wl_in[1],  wl_in[2],  wl_in[3],  wl_in[4],  wl_in[5],  wl_in[6]};

v_duct = newv;
BooleanDifference(v_duct) = { Volume{v_outer}; Delete; }{ Volume{v_inner}; Delete; };

// Forward 3D DSI compression bump ahead of lower cowl lip (x in [0.42, 0.70])
v_bump = newv;
Sphere(v_bump) = {0.56, 0.23, cz, 0.10};
Dilate {{0.56, 0.23, cz}, {1.40, 0.65, 1.10}} { Volume{v_bump}; }

BooleanUnion(100) = { Volume{v_duct}; Delete; }{ Volume{v_bump}; Delete; };

Mesh.CharacteristicLengthMin = 0.008;
Mesh.CharacteristicLengthMax = 0.022;
Mesh.CharacteristicLengthFromCurvature = 16;
