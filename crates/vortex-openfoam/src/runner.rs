use std::path::Path;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ExecutionTarget {
    Local,
    DockerOrbStack { image: String },
    RemoteSsh { host: String, remote_dir: String },
}

#[derive(Debug, Clone, PartialEq)]
pub struct OpenFoamResidual {
    pub time: f64,
    pub field: String,
    pub initial_residual: f64,
    pub final_residual: f64,
}

pub fn build_launch_command(
    target: &ExecutionTarget,
    case_dir: &Path,
    solver_name: &str,
) -> String {
    let dir = case_dir.display();
    match target {
        ExecutionTarget::Local => {
            format!("cd \"{dir}\" && blockMesh && {solver_name}")
        }
        ExecutionTarget::DockerOrbStack { image } => {
            format!(
                "docker run --rm -v \"{dir}:/case\" -w /case {image} bash -lc \"blockMesh && {solver_name}\""
            )
        }
        ExecutionTarget::RemoteSsh { host, remote_dir } => {
            format!(
                "rsync -avz \"{dir}/\" \"{host}:{remote_dir}/\" && ssh {host} \"cd {remote_dir} && blockMesh && {solver_name}\""
            )
        }
    }
}

pub fn parse_residual_log(log: &str) -> Vec<OpenFoamResidual> {
    let mut out = Vec::new();
    let mut current_time = 0.0f64;

    for line in log.lines() {
        let trimmed = line.trim();
        if let Some(rest) = trimmed.strip_prefix("Time = ") {
            if let Ok(t) = rest.trim().parse::<f64>() {
                current_time = t;
            }
        } else if trimmed.contains("Solving for ") {
            // Example: "smoothSolver:  Solving for Ux, Initial residual = 0.123, Final residual = 1.2e-05, No Iterations 3"
            let field = trimmed
                .split("Solving for ")
                .nth(1)
                .and_then(|s| s.split(',').next())
                .unwrap_or("unknown")
                .trim()
                .to_string();
            let initial_residual = extract_after(trimmed, "Initial residual = ").unwrap_or(0.0);
            let final_residual = extract_after(trimmed, "Final residual = ").unwrap_or(0.0);
            out.push(OpenFoamResidual {
                time: current_time,
                field,
                initial_residual,
                final_residual,
            });
        }
    }
    out
}

fn extract_after(line: &str, needle: &str) -> Option<f64> {
    let rest = line.split(needle).nth(1)?;
    let token = rest.split(',').next()?.trim();
    token.parse::<f64>().ok()
}
