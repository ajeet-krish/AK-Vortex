SetFactory("OpenCASCADE");

// Finned Robotics Actuator Housing (crossflow along +X, axis along Z)
cx = 0.70;
cy = 0.50;
z0 = 0.22;
H = 0.56;

Cylinder(1) = {cx, cy, z0, 0, 0, H, 0.15};

For k In {0:5}
  ang = k * Pi / 3.0;
  Box(10 + k) = {cx + 0.11, cy - 0.020, z0 + 0.03, 0.14, 0.040, H - 0.06};
  Rotate {{0, 0, 1}, {cx, cy, z0}, ang} { Volume{10 + k}; }
EndFor

BooleanUnion(20) = { Volume{1}; Delete; }{ Volume{10:15}; Delete; };

Mesh.CharacteristicLengthMin = 0.008;
Mesh.CharacteristicLengthMax = 0.020;
Mesh.CharacteristicLengthFromCurvature = 12;
