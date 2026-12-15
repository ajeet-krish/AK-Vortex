SetFactory("OpenCASCADE");

// Axisymmetric Bellmouth Ducted Fan Shroud + Center Hub + 4 Radial Stator Struts
// Axis along X at y = 0.5, z = 0.5
cy = 0.50;
cz = 0.50;

Point(1) = {0.52, cy + 0.23, cz};
Point(2) = {0.62, cy + 0.20, cz};
Point(3) = {0.85, cy + 0.19, cz};
Point(4) = {1.10, cy + 0.20, cz};
Point(5) = {1.10, cy + 0.25, cz};
Point(6) = {0.85, cy + 0.26, cz};
Point(7) = {0.60, cy + 0.27, cz};
Point(8) = {0.52, cy + 0.26, cz};

Spline(1) = {1, 2, 3, 4};
Line(2) = {4, 5};
Spline(3) = {5, 6, 7, 8};
Line(4) = {8, 1};
Curve Loop(1) = {1, 2, 3, 4};
Plane Surface(1) = {1};

shroud_vol[] = Extrude {{1, 0, 0}, {0, cy, cz}, 2*Pi} {
  Surface{1};
};

// Center nosecone hub (ellipsoid along X)
Sphere(10) = {0.82, cy, cz, 0.08};
Dilate {{0.82, cy, cz}, {2.75, 1.0, 1.0}} { Volume{10}; }

// 4 radial stator struts
Box(11) = {0.84, cy - 0.21, cz - 0.02, 0.10, 0.42, 0.04};
Box(12) = {0.84, cy - 0.02, cz - 0.21, 0.10, 0.04, 0.42};

BooleanUnion(20) = { Volume{shroud_vol[1]}; Delete; }{ Volume{10, 11, 12}; Delete; };

Mesh.CharacteristicLengthMin = 0.008;
Mesh.CharacteristicLengthMax = 0.020;
Mesh.CharacteristicLengthFromCurvature = 14;
