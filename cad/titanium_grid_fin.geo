SetFactory("OpenCASCADE");

// 9-Cell Supersonic Titanium Grid Fin + Root Mounting Shaft
x0 = 0.60;
chord = 0.30;

// 4 horizontal ribs + 4 vertical ribs
Box(1) = {x0, 0.220, 0.22, chord, 0.050, 0.56};
Box(2) = {x0, 0.390, 0.22, chord, 0.050, 0.56};
Box(3) = {x0, 0.560, 0.22, chord, 0.050, 0.56};
Box(4) = {x0, 0.730, 0.22, chord, 0.050, 0.56};

Box(5) = {x0, 0.22, 0.220, chord, 0.56, 0.050};
Box(6) = {x0, 0.22, 0.390, chord, 0.56, 0.050};
Box(7) = {x0, 0.22, 0.560, chord, 0.56, 0.050};
Box(8) = {x0, 0.22, 0.730, chord, 0.56, 0.050};

// Root mounting shaft
Box(9) = {x0 + 0.05, 0.06, 0.44, chord - 0.08, 0.18, 0.12};

BooleanUnion(20) = { Volume{1}; Delete; }{ Volume{2:9}; Delete; };

Mesh.CharacteristicLengthMin = 0.010;
Mesh.CharacteristicLengthMax = 0.022;
Mesh.CharacteristicLengthFromCurvature = 12;
