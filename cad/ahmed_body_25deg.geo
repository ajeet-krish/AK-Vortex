SetFactory("OpenCASCADE");

// Watertight 25-degree slant-back Ahmed Body (units: meters)
// Flow is +X: rounded nose at x = 0.55 (-X), 25 deg rear slant at x = 1.20 (+X)
// Body: L = 0.65, H = 0.18 (y in [0.06, 0.24]), W = 0.24 (z in [0.38, 0.62])

x0 = 0.55;
L = 0.65;
H = 0.18;
y0 = 0.06;
z0 = 0.38;
W = 0.24;

slant_len = 0.22 * L;
slant_drop = slant_len * Tan(25.0 * Pi / 180.0);
x_slant = x0 + L - slant_len;
x_rear = x0 + L;
y_top = y0 + H;
y_rear_top = y_top - slant_drop;

// Extrude main profile along Z, then fillet the leading nose edges
Point(1) = {x0, y0, z0};
Point(2) = {x0, y_top, z0};
Point(3) = {x_slant, y_top, z0};
Point(4) = {x_rear, y_rear_top, z0};
Point(5) = {x_rear, y0, z0};

Line(1) = {1, 2};
Line(2) = {2, 3};
Line(3) = {3, 4};
Line(4) = {4, 5};
Line(5) = {5, 1};
Curve Loop(1) = {1, 2, 3, 4, 5};
Plane Surface(1) = {1};

Extrude {0, 0, W} {
  Surface{1};
}

// Fillet the top and bottom nose edges facing -X inlet (edges near x = x0)
nose_edges() = Curve In BoundingBox{x0 - 0.005, y0 - 0.005, z0 - 0.005, x0 + 0.005, y_top + 0.005, z0 + W + 0.005};
Fillet{1}{nose_edges()}{0.045}

// 4 cylindrical stilts supporting the body above floor y = 0
Cylinder(10) = {x0 + 0.12, 0.0, z0 + 0.045, 0, y0 + 0.01, 0, 0.014};
Cylinder(11) = {x0 + 0.12, 0.0, z0 + W - 0.045, 0, y0 + 0.01, 0, 0.014};
Cylinder(12) = {x_rear - 0.10, 0.0, z0 + 0.045, 0, y0 + 0.01, 0, 0.014};
Cylinder(13) = {x_rear - 0.10, 0.0, z0 + W - 0.045, 0, y0 + 0.01, 0, 0.014};

BooleanUnion(20) = { Volume{1}; Delete; }{ Volume{10, 11, 12, 13}; Delete; };

Mesh.CharacteristicLengthMin = 0.008;
Mesh.CharacteristicLengthMax = 0.022;
Mesh.CharacteristicLengthFromCurvature = 12;
