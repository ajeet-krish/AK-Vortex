//! Contract tests for the agent-facing control plane: compact stdout under
//! the byte cap, stable exit codes, artifacts on disk, and refusal rules.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

const CAP: usize = 2048;

fn vortex() -> Command {
    Command::new(env!("CARGO_BIN_EXE_vortex"))
}

fn workspace_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("..")
        .canonicalize()
        .expect("workspace root")
}

fn case_path(name: &str) -> PathBuf {
    workspace_root().join("cases").join(name)
}

fn temp_dir(tag: &str) -> PathBuf {
    let dir =
        std::env::temp_dir().join(format!("ak-vortex-cli-test-{}-{}", tag, std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).expect("temp dir");
    dir
}

fn assert_bounded(stdout: &[u8], what: &str) {
    let text = String::from_utf8_lossy(stdout);
    assert!(
        stdout.len() <= CAP,
        "{what} stdout is {} bytes, over the {CAP} byte cap: {text}",
        stdout.len()
    );
}

#[test]
fn capabilities_is_compact_and_lists_exit_codes() {
    let out = vortex().args(["capabilities", "--json"]).output().unwrap();
    assert!(out.status.success());
    assert_bounded(&out.stdout, "capabilities");
    let v: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(v["schema_version"], "1");
    let codes: Vec<i64> = v["exit_codes"]
        .as_array()
        .unwrap()
        .iter()
        .map(|e| e["code"].as_i64().unwrap())
        .collect();
    assert_eq!(codes, vec![0, 1, 2, 3, 4, 5]);
}

#[test]
fn inspect_and_validate_are_bounded_and_structured() {
    let case = case_path("3d_sphere_re100.json");
    let out = vortex()
        .args(["inspect"])
        .arg(&case)
        .arg("--json")
        .output()
        .unwrap();
    assert!(out.status.success());
    assert_bounded(&out.stdout, "inspect");
    let v: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(v["cells"], 65536);
    assert!(
        v.get("u").is_none(),
        "inspect must not include field arrays"
    );

    let out = vortex()
        .args(["validate"])
        .arg(&case)
        .arg("--json")
        .output()
        .unwrap();
    assert!(out.status.success());
    assert_bounded(&out.stdout, "validate");
    let v: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(v["valid"], true);

    // Unknown job field names the field and exits 2.
    let dir = temp_dir("badjob");
    let bad = dir.join("bad_job.json");
    fs::write(
        &bad,
        r#"{"schema_version":"1","id":"x","case":"missing.json","bogus":1}"#,
    )
    .unwrap();
    let out = vortex()
        .args(["validate"])
        .arg(&bad)
        .arg("--json")
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(2));
    assert_bounded(&out.stdout, "validate error");
    let v: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(v["error"]["code"], "parse_error");
    assert_eq!(v["error"]["field"], "bogus");
    assert_eq!(v["error"]["exit_code"], 2);
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn plan_returns_verdicts_and_bounds_output() {
    let case = case_path("3d_sphere_re100.json");
    let out = vortex()
        .args(["plan"])
        .arg(&case)
        .args(["--json", "--backend", "cpu", "--max-mem", "1G"])
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(0));
    assert_bounded(&out.stdout, "plan fits");
    let v: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(v["verdict"], "fits");

    // Tiny cap forces over_budget with a suggested grid; exit 4.
    let out = vortex()
        .args(["plan"])
        .arg(&case)
        .args(["--json", "--backend", "cpu", "--max-mem", "12M"])
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(4));
    assert_bounded(&out.stdout, "plan over_budget");
    let v: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(v["verdict"], "over_budget");
    assert!(v["hint"].as_str().unwrap().contains("reduce grid"));

    // Unsupported analysis yields verdict unsupported, exit 2.
    let dir = temp_dir("unsupported");
    let job = dir.join("job.json");
    let case_text = fs::read_to_string(case).unwrap();
    fs::write(
        &job,
        format!(
            r#"{{"schema_version":"1","id":"x","case":{},"analysis":"nope"}}"#,
            case_text
        ),
    )
    .unwrap();
    let out = vortex()
        .args(["plan"])
        .arg(&job)
        .arg("--json")
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(2));
    assert_bounded(&out.stdout, "plan unsupported");
    let v: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(v["verdict"], "unsupported");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn run_writes_artifacts_and_refuses_overwrite_without_force() {
    let dir = temp_dir("run");
    let out_dir = dir.join("run_out");
    let case = case_path("2d_cavity_re100.json");
    let out = vortex()
        .args(["run"])
        .arg(&case)
        .args(["--steps", "40", "--cpu", "--json", "--out"])
        .arg(&out_dir)
        .output()
        .unwrap();
    assert_eq!(
        out.status.code(),
        Some(0),
        "stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert_bounded(&out.stdout, "run --json");
    let v: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(v["status"], "ok");
    assert_eq!(v["exit_code"], 0);
    assert_eq!(v["steps_completed"], 40);
    for name in [
        "job.json",
        "result.json",
        "manifest.json",
        "logs/solver.log",
        "snapshot.json",
        "field.vtk",
    ] {
        assert!(out_dir.join(name).exists(), "missing {name}");
    }
    // Logs never go to stdout; JSON mode stdout is one object.
    let text = String::from_utf8_lossy(&out.stdout);
    assert_eq!(
        text.trim().lines().count(),
        1,
        "stdout must be one JSON line"
    );

    // Second run into the same directory refuses with exit 2 and names the field.
    let again = vortex()
        .args(["run"])
        .arg(&case)
        .args(["--steps", "40", "--cpu", "--json", "--out"])
        .arg(&out_dir)
        .output()
        .unwrap();
    assert_eq!(again.status.code(), Some(2));
    assert_bounded(&again.stdout, "run conflict");
    let v: serde_json::Value = serde_json::from_slice(&again.stdout).unwrap();
    assert_eq!(v["error"]["code"], "output_exists");
    assert_eq!(v["error"]["field"], "out");

    // result reads the bounded summary from the run directory.
    let res = vortex()
        .args(["result"])
        .arg(&out_dir)
        .arg("--json")
        .output()
        .unwrap();
    assert!(res.status.success());
    assert_bounded(&res.stdout, "result");
    let v: serde_json::Value = serde_json::from_slice(&res.stdout).unwrap();
    assert_eq!(v["status"], "ok");
    assert_eq!(v["steps"], 40);

    // --force allows overwrite.
    let forced = vortex()
        .args(["run"])
        .arg(&case)
        .args(["--steps", "40", "--cpu", "--json", "--force", "--out"])
        .arg(&out_dir)
        .output()
        .unwrap();
    assert_eq!(forced.status.code(), Some(0));
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn errors_are_structured_json_on_stdout() {
    let out = vortex()
        .args(["result", "does-not-exist-xyz", "--json"])
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(2));
    assert_bounded(&out.stdout, "result error");
    let v: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(v["error"]["code"], "result_not_found");
    assert_eq!(v["error"]["exit_code"], 2);
}
