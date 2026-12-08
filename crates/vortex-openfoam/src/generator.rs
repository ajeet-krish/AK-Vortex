use std::fs;
use std::path::{Path, PathBuf};

use vortex_ir::{BoundaryKind, CaseDocument};

#[derive(Debug, Clone)]
pub struct GeneratedCase {
    pub root_dir: PathBuf,
    pub solver_name: String,
    pub files_written: Vec<String>,
}

pub fn select_openfoam_solver(case: &CaseDocument) -> &'static str {
    if case.fluid.mach > 0.3 {
        "rhoPimpleFoam"
    } else if case
        .boundaries
        .iter()
        .any(|b| matches!(b.kind, BoundaryKind::MovingWall { .. }))
    {
        "icoFoam"
    } else {
        "pimpleFoam"
    }
}

pub fn generate_openfoam_case(
    case: &CaseDocument,
    out_dir: &Path,
) -> Result<GeneratedCase, String> {
    let solver = select_openfoam_solver(case).to_string();
    let zero_dir = out_dir.join("0");
    let const_dir = out_dir.join("constant");
    let sys_dir = out_dir.join("system");

    fs::create_dir_all(&zero_dir).map_err(|e| e.to_string())?;
    fs::create_dir_all(&const_dir).map_err(|e| e.to_string())?;
    fs::create_dir_all(&sys_dir).map_err(|e| e.to_string())?;

    let mut files_written = Vec::new();
    let compressible = case.fluid.mach > 0.3;

    // 0/U
    let u_in = case.fluid.u_inflow;
    let u_content = format!(
        "FoamFile\n{{\n    version     2.0;\n    format      ascii;\n    class       volVectorField;\n    object      U;\n}}\ndimensions      [0 1 -1 0 0 0 0];\ninternalField   uniform ({u_in} 0 0);\nboundaryField\n{{\n    inlet {{ type fixedValue; value uniform ({u_in} 0 0); }}\n    outlet {{ type zeroGradient; }}\n    walls {{ type noSlip; }}\n    frontAndBack {{ type empty; }}\n}}\n"
    );
    write_foam_file(&zero_dir.join("U"), &u_content, &mut files_written)?;

    // 0/p
    let p_dims = if compressible {
        "[1 -1 -2 0 0 0 0]"
    } else {
        "[0 2 -2 0 0 0 0]"
    };
    let p_init = if compressible { "101325" } else { "0" };
    let p_content = format!(
        "FoamFile\n{{\n    version     2.0;\n    format      ascii;\n    class       volScalarField;\n    object      p;\n}}\ndimensions      {p_dims};\ninternalField   uniform {p_init};\nboundaryField\n{{\n    inlet {{ type zeroGradient; }}\n    outlet {{ type fixedValue; value uniform {p_init}; }}\n    walls {{ type zeroGradient; }}\n    frontAndBack {{ type empty; }}\n}}\n"
    );
    write_foam_file(&zero_dir.join("p"), &p_content, &mut files_written)?;

    if compressible {
        let t_ref = case.fluid.t_ref;
        let t_content = format!(
            "FoamFile\n{{\n    version     2.0;\n    format      ascii;\n    class       volScalarField;\n    object      T;\n}}\ndimensions      [0 0 0 1 0 0 0];\ninternalField   uniform {t_ref};\nboundaryField\n{{\n    inlet {{ type fixedValue; value uniform {t_ref}; }}\n    outlet {{ type zeroGradient; }}\n    walls {{ type zeroGradient; }}\n    frontAndBack {{ type empty; }}\n}}\n"
        );
        write_foam_file(&zero_dir.join("T"), &t_content, &mut files_written)?;
    }

    // constant/transportProperties
    let nu = (case.fluid.u_inflow * case.grid.ly) / case.fluid.reynolds.max(1.0);
    let transport = format!(
        "FoamFile\n{{\n    version     2.0;\n    format      ascii;\n    class       dictionary;\n    object      transportProperties;\n}}\ntransportModel  Newtonian;\nnu              [0 2 -1 0 0 0 0] {nu:.6e};\n"
    );
    write_foam_file(
        &const_dir.join("transportProperties"),
        &transport,
        &mut files_written,
    )?;

    // constant/turbulenceProperties
    let turb_model = if case.fluid.reynolds > 2000.0 {
        "RAS;\nRAS\n{\n    RASModel kOmegaSST;\n    turbulence on;\n    printCoeffs on;\n}"
    } else {
        "laminar;"
    };
    let turb = format!(
        "FoamFile\n{{\n    version     2.0;\n    format      ascii;\n    class       dictionary;\n    object      turbulenceProperties;\n}}\nsimulationType  {turb_model}\n"
    );
    write_foam_file(
        &const_dir.join("turbulenceProperties"),
        &turb,
        &mut files_written,
    )?;

    // system/blockMeshDict
    let lx = case.grid.lx;
    let ly = case.grid.ly;
    let lz = if case.grid.lz > 0.0 {
        case.grid.lz
    } else {
        0.1
    };
    let nx = case.grid.nx;
    let ny = case.grid.ny;
    let nz = case.grid.nz.max(1);
    let block_mesh = format!(
        "FoamFile\n{{\n    version     2.0;\n    format      ascii;\n    class       dictionary;\n    object      blockMeshDict;\n}}\nscale 1;\nvertices\n(\n    (0 0 0)\n    ({lx} 0 0)\n    ({lx} {ly} 0)\n    (0 {ly} 0)\n    (0 0 {lz})\n    ({lx} 0 {lz})\n    ({lx} {ly} {lz})\n    (0 {ly} {lz})\n);\nblocks\n(\n    hex (0 1 2 3 4 5 6 7) ({nx} {ny} {nz}) simpleGrading (1 1 1)\n);\n"
    );
    write_foam_file(
        &sys_dir.join("blockMeshDict"),
        &block_mesh,
        &mut files_written,
    )?;

    if !case.geometry.is_empty() {
        let snappy = format!(
            "FoamFile\n{{\n    version     2.0;\n    format      ascii;\n    class       dictionary;\n    object      snappyHexMeshDict;\n}}\ncastellatedMesh true;\nsnap            true;\naddLayers       false;\n// Obstacles: {} entities from AK-Vortex IR\n",
            case.geometry.len()
        );
        write_foam_file(
            &sys_dir.join("snappyHexMeshDict"),
            &snappy,
            &mut files_written,
        )?;
    }

    // system/controlDict
    let control = format!(
        "FoamFile\n{{\n    version     2.0;\n    format      ascii;\n    class       dictionary;\n    object      controlDict;\n}}\napplication     {solver};\nstartFrom       startTime;\nstartTime       0;\nstopAt          endTime;\nendTime         1.0;\ndeltaT          0.001;\nwriteControl    timeStep;\nwriteInterval   50;\n"
    );
    write_foam_file(&sys_dir.join("controlDict"), &control, &mut files_written)?;

    // system/fvSchemes & system/fvSolution
    let fv_schemes = "FoamFile\n{\n    version     2.0;\n    format      ascii;\n    class       dictionary;\n    object      fvSchemes;\n}\nddtSchemes { default Euler; }\ngradSchemes { default Gauss linear; }\ndivSchemes { default none; div(phi,U) Gauss linearUpwind grad(U); }\nlaplacianSchemes { default Gauss linear corrected; }\n";
    write_foam_file(&sys_dir.join("fvSchemes"), fv_schemes, &mut files_written)?;

    let fv_solution = "FoamFile\n{\n    version     2.0;\n    format      ascii;\n    class       dictionary;\n    object      fvSolution;\n}\nsolvers { p { solver GAMG; tolerance 1e-6; relTol 0.1; } U { solver smoothSolver; smoother symGaussSeidel; tolerance 1e-6; relTol 0.1; } }\nPIMPLE { nOuterCorrectors 1; nCorrectors 2; }\n";
    write_foam_file(&sys_dir.join("fvSolution"), fv_solution, &mut files_written)?;

    Ok(GeneratedCase {
        root_dir: out_dir.to_path_buf(),
        solver_name: solver,
        files_written,
    })
}

fn write_foam_file(
    path: &Path,
    content: &str,
    written: &mut Vec<String>,
) -> Result<(), String> {
    fs::write(path, content).map_err(|e| format!("Failed writing {}: {e}", path.display()))?;
    written.push(path.to_string_lossy().to_string());
    Ok(())
}
