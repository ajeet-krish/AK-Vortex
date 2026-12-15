SetFactory("OpenCASCADE");
Geometry.OCCTargetUnit = "M";
Merge "grid_fin.step";

// Rigid-body orientation for AK-Vortex +X supersonic flow:
// Crucible-FEA STEP frame: X=[0,0.28] span, Y=[-0.115,0.115] width, Z=[-0.025,0.025] waffle chord.
// Two +90 deg rotations map (x, y, z) -> (z, x, y):
//   X'=[-0.025,0.025] (chord into +X flow), Y'=[0,0.28] (span), Z'=[-0.115,0.115] (width).
v[] = Volume{:};
Rotate {{0, 1, 0}, {0, 0, 0}, Pi/2} { Volume{v[]}; }
Rotate {{1, 0, 0}, {0, 0, 0}, Pi/2} { Volume{v[]}; }
Translate {0.185, 0.085, 0.225} { Volume{v[]}; }

Mesh.CharacteristicLengthMin = 0.003;
Mesh.CharacteristicLengthMax = 0.008;
Mesh.CharacteristicLengthFromCurvature = 12;
