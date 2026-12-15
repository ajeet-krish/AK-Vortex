SetFactory("OpenCASCADE");

// Watertight Benchmark Sphere (center = (0.6, 0.5, 0.5), R = 0.125 m)
Sphere(1) = {0.6, 0.5, 0.5, 0.125};

Mesh.CharacteristicLengthMin = 0.008;
Mesh.CharacteristicLengthMax = 0.018;
Mesh.CharacteristicLengthFromCurvature = 16;
