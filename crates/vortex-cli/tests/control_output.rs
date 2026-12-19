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
    let mut codes: Vec<i64> = v["exit_codes"]
        .as_object()
        .unwrap()
        .keys()
        .map(|k| k.parse::<i64>().unwrap())
        .collect();
    codes.sort();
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

fn plan_hash_for(case: &Path, out_dir: &Path, extra: &[&str]) -> String {
    let out = vortex()
        .args(["plan"])
        .arg(case)
        .args(["--steps", "40", "--cpu", "--json", "--out"])
        .arg(out_dir)
        .args(extra)
        .output()
        .unwrap();
    assert_eq!(
        out.status.code(),
        Some(0),
        "plan failed: {}",
        String::from_utf8_lossy(&out.stdout)
    );
    let v: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    v["plan_hash"].as_str().unwrap().to_string()
}

#[test]
fn run_writes_artifacts_and_refuses_overwrite_without_force() {
    let dir = temp_dir("run");
    let out_dir = dir.join("run_out");
    let case = case_path("2d_cavity_re100.json");
    let hash = plan_hash_for(&case, &out_dir, &[]);

    let no_approval = vortex()
        .args(["run"])
        .arg(&case)
        .args(["--steps", "40", "--cpu", "--json", "--out"])
        .arg(&out_dir)
        .output()
        .unwrap();
    assert_eq!(no_approval.status.code(), Some(4));
    let v: serde_json::Value = serde_json::from_slice(&no_approval.stdout).unwrap();
    assert_eq!(v["error"]["code"], "approval_required");
    assert!(!out_dir.exists(), "refused run must not create output");

    let mismatch = vortex()
        .args(["run"])
        .arg(&case)
        .args(["--steps", "40", "--cpu", "--json", "--out"])
        .arg(&out_dir)
        .args(["--approve", "deadbeef"])
        .output()
        .unwrap();
    assert_eq!(mismatch.status.code(), Some(4));
    let v: serde_json::Value = serde_json::from_slice(&mismatch.stdout).unwrap();
    assert_eq!(v["error"]["code"], "approval_mismatch");

    let out = vortex()
        .args(["run"])
        .arg(&case)
        .args(["--steps", "40", "--cpu", "--json", "--out"])
        .arg(&out_dir)
        .args(["--approve", &hash])
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(0), "stderr: {}", String::from_utf8_lossy(&out.stderr));
    assert_bounded(&out.stdout, "run --json");
    let v: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(v["status"], "ok");
    assert_eq!(v["execution_outcome"], "completed");
    assert_eq!(v["exit_code"], 0);
    assert_eq!(v["steps_completed"], 40);
    assert!(v["verification_verdict"].is_string());
    let result_json: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(out_dir.join("result.json")).unwrap()).unwrap();
    assert!(result_json["conventions"].is_object());
    assert!(result_json["verification"]["verdict"].is_string());
    assert!(result_json["provenance"]["approval"]["plan_hash"] == hash);
    for name in [
        "job.json", "result.json", "manifest.json", "history.jsonl", "logs/solver.log",
        "snapshot.json", "field.vtk",
    ] {
        assert!(out_dir.join(name).exists(), "missing {name}");
    }
    let text = String::from_utf8_lossy(&out.stdout);
    assert_eq!(text.trim().lines().count(), 1, "stdout must be one JSON line");

    let again = vortex()
        .args(["run"])
        .arg(&case)
        .args(["--steps", "40", "--cpu", "--json", "--out"])
        .arg(&out_dir)
        .args(["--approve", &hash])
        .output()
        .unwrap();
    assert_eq!(again.status.code(), Some(2));
    let v: serde_json::Value = serde_json::from_slice(&again.stdout).unwrap();
    assert_eq!(v["error"]["code"], "output_exists");
    assert_eq!(v["error"]["field"], "out");

    let res = vortex().args(["result"]).arg(&out_dir).arg("--json").output().unwrap();
    assert!(res.status.success());
    assert_bounded(&res.stdout, "result");
    let v: serde_json::Value = serde_json::from_slice(&res.stdout).unwrap();
    assert_eq!(v["steps"], 40);
    assert!(v["verification_verdict"].is_string());

    for verb in ["status", "verify"] {
        let st = vortex().args([verb]).arg(&out_dir).arg("--json").output().unwrap();
        assert!(st.status.success());
        assert_bounded(&st.stdout, verb);
        let v: serde_json::Value = serde_json::from_slice(&st.stdout).unwrap();
        assert_eq!(v["phase"], "completed");
        assert!(v["verification_verdict"].is_string());
        assert_eq!(v["eta"], "unknown");
    }

    let forced = vortex()
        .args(["run"])
        .arg(&case)
        .args(["--steps", "40", "--cpu", "--json", "--force", "--out"])
        .arg(&out_dir)
        .args(["--approve", &hash])
        .output()
        .unwrap();
    assert_eq!(forced.status.code(), Some(0));
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn diagnostics_registry_covers_emitted_codes() {
    let root = workspace_root();
    let out = Command::new("python3")
        .args(["scripts/check_diagnostics_registry.py"])
        .current_dir(&root)
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "diagnostics registry check failed: {}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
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
