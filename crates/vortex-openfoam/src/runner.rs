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

/// Wrap a value in single quotes so a shell treats it as one literal
/// argument, escaping any embedded single quote the POSIX way.
fn shell_quote(value: &str) -> String {
    format!("'{}'", value.replace('\'', "'\"'\"'"))
}

/// Solver names reach the command line, so restrict them to characters
/// that cannot alter the surrounding shell syntax.
fn is_safe_solver_name(name: &str) -> bool {
    !name.is_empty()
        && name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '_')
}

pub fn build_launch_command(
    target: &ExecutionTarget,
    case_dir: &Path,
    solver_name: &str,
) -> String {
    let dir = shell_quote(&case_dir.display().to_string());
    let solver = if is_safe_solver_name(solver_name) {
        solver_name.to_string()
    } else {
        shell_quote("unsupported-solver-name")
    };
    match target {
        ExecutionTarget::Local => {
            format!("cd {dir} && blockMesh && {solver}")
        }
        ExecutionTarget::DockerOrbStack { image } => {
            let volume = shell_quote(&format!("{}:/case", case_dir.display()));
            let image = shell_quote(image);
            let inner = shell_quote(&format!("blockMesh && {solver}"));
            format!("docker run --rm -v {volume} -w /case {image} bash -lc {inner}")
        }
        ExecutionTarget::RemoteSsh { host, remote_dir } => {
            let source = shell_quote(&format!("{}/", case_dir.display()));
            let dest = shell_quote(&format!("{host}:{remote_dir}/"));
            let inner = shell_quote(&format!(
                "cd {} && blockMesh && {solver}",
                shell_quote(remote_dir)
            ));
            let ssh_host = shell_quote(host);
            format!("rsync -avz {source} {dest} && ssh {ssh_host} {inner}")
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn path_with_space_stays_one_quoted_token() {
        let cmd = build_launch_command(
            &ExecutionTarget::Local,
            Path::new("/tmp/my case"),
            "simpleFoam",
        );
        assert_eq!(cmd, "cd '/tmp/my case' && blockMesh && simpleFoam");
    }

    #[test]
    fn metacharacter_host_is_quoted_and_cannot_split() {
        let cmd = build_launch_command(
            &ExecutionTarget::RemoteSsh {
                host: ";rm -rf /".to_string(),
                remote_dir: "/home/u/case".to_string(),
            },
            Path::new("/tmp/case"),
            "simpleFoam",
        );
        let expected = concat!(
            "rsync -avz '/tmp/case/' ';rm -rf /:/home/u/case/' ",
            "&& ssh ';rm -rf /' ",
            "'cd '\"'\"'/home/u/case'\"'\"' && blockMesh && simpleFoam'"
        );
        assert_eq!(cmd, expected);
        assert!(cmd.contains("ssh ';rm -rf /' "));
        assert!(!cmd.contains("&& ssh ;"));
    }

    #[test]
    fn remote_dir_with_space_is_quoted_both_locally_and_remotely() {
        let cmd = build_launch_command(
            &ExecutionTarget::RemoteSsh {
                host: "example.com".to_string(),
                remote_dir: "/home/u/my case".to_string(),
            },
            Path::new("/tmp/case"),
            "simpleFoam",
        );
        let expected = concat!(
            "rsync -avz '/tmp/case/' 'example.com:/home/u/my case/' ",
            "&& ssh 'example.com' ",
            "'cd '\"'\"'/home/u/my case'\"'\"' && blockMesh && simpleFoam'"
        );
        assert_eq!(cmd, expected);
    }

    #[test]
    fn unsafe_solver_name_is_neutralised() {
        let cmd = build_launch_command(
            &ExecutionTarget::Local,
            Path::new("/tmp/case"),
            "pimple; rm -rf /",
        );
        assert_eq!(
            cmd,
            "cd '/tmp/case' && blockMesh && 'unsupported-solver-name'"
        );
        assert!(!cmd.contains("pimple"));
        assert!(!cmd.contains("rm -rf"));
    }

    #[test]
    fn happy_path_still_contains_block_mesh() {
        let cmd = build_launch_command(
            &ExecutionTarget::DockerOrbStack {
                image: "openfoam/openfoam:2312".to_string(),
            },
            Path::new("/tmp/case"),
            "simpleFoam",
        );
        assert_eq!(
            cmd,
            concat!(
                "docker run --rm -v '/tmp/case:/case' -w /case ",
                "'openfoam/openfoam:2312' bash -lc 'blockMesh && simpleFoam'"
            )
        );
        assert!(cmd.contains("blockMesh"));
    }
}
