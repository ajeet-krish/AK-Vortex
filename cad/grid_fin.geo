SetFactory("OpenCASCADE");
Geometry.OCCTargetUnit = "M";
Merge "grid_fin.step";

vols() = Volume "*";
Physical Volume("ti6al4v") = {vols()};

surfs() = Surface "*";
Physical Surface("boundary_faces") = {surfs()};

Mesh.CharacteristicLengthMin = 0.0040;
Mesh.CharacteristicLengthMax = 0.0110;
Mesh.CharacteristicLengthFromCurvature = 10;
Mesh.HighOrderOptimize = 2;
Mesh.ElementOrder = 2;
Mesh.SecondOrderIncomplete = 1;
