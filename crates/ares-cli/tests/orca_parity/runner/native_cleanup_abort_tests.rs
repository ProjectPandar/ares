use std::fs;

use serde_json::Value;

use super::{
    AttemptResult, Detection, IncidentLine, MARKER_FILE, MAX_NATIVE_ATTEMPTS, RunConfig, RunError,
    detect, incident_line, run_capped,
};

const STDOUT_52: &[u8] = b"run found error, return -52, exit...\n";
const STDERR_ABORT: &[u8] = concat!(
    "terminate called after throwing an instance of 'boost::filesystem::filesystem_error'\n",
    "  what():  boost::filesystem::remove: Directory not empty [system:39]: \"3D\"\n"
)
.as_bytes();
const WARNING: &[u8] =
    b"cube is too close to exclusion area. There may be collisions when printing.\n\n";

fn abort_with_warning() -> Vec<u8> {
    let mut stderr = WARNING.to_vec();
    stderr.extend_from_slice(STDERR_ABORT);
    stderr
}

fn args(items: &[&str]) -> Vec<std::ffi::OsString> {
    items.iter().map(std::ffi::OsString::from).collect()
}

fn config<'a>(
    artifact: &'a std::path::Path,
    cwd: &'a std::path::Path,
    args: &'a [std::ffi::OsString],
) -> RunConfig<'a> {
    RunConfig {
        artifact_dir: artifact,
        source_cwd: cwd,
        args,
        test: "suite::native_cleanup_abort_tests::replay",
        lane: "seeded",
    }
}

fn marker(artifact: &std::path::Path) -> Value {
    serde_json::from_slice(&fs::read(artifact.join(MARKER_FILE)).unwrap()).unwrap()
}

#[test]
fn detect_requires_signal_six_and_both_exact_lines() {
    assert_eq!(detect(Some(6), STDERR_ABORT), Some(Detection { signal: 6 }));
    assert_eq!(
        detect(Some(6), &abort_with_warning()),
        Some(Detection { signal: 6 })
    );
    let reversed = [
        b"  what():  boost::filesystem::remove: Directory not empty [system:39]: \"3D\"\n"
            .as_slice(),
        b"terminate called after throwing an instance of 'boost::filesystem::filesystem_error'\n",
    ]
    .concat();
    assert_eq!(detect(Some(6), &reversed), Some(Detection { signal: 6 }));
    assert!(detect(None, STDERR_ABORT).is_none());
    assert!(detect(Some(11), STDERR_ABORT).is_none());
    assert!(detect(Some(6), b"").is_none());
    let exception =
        b"terminate called after throwing an instance of 'boost::filesystem::filesystem_error'\n";
    let message =
        b"  what():  boost::filesystem::remove: Directory not empty [system:39]: \"3D\"\n";
    assert!(detect(Some(6), exception).is_none());
    assert!(detect(Some(6), message).is_none());
    for altered in [
        b"terminate called after throwing an instance of 'std::runtime_error'\n  what():  boost::filesystem::remove: Directory not empty [system:39]: \"3D\"\n".as_slice(),
        b"terminate called after throwing an instance of 'boost::filesystem::filesystem_error'\n  what():  boost::filesystem::remove: Directory not empty [system:2]: \"3D\"\n",
        b"terminate called after throwing an instance of 'boost::filesystem::filesystem_error'\n  what():  boost::filesystem::remove: Directory not empty [system:39]: \"3D/Objects\"\n",
        b"terminate called after throwing an instance of 'boost::filesystem::filesystem_error'\n  what():  boost::filesystem::remove: Directory not empty [system:39]: \"3D\" extra\n",
        b"prefix terminate called after throwing an instance of 'boost::filesystem::filesystem_error'\n  what():  boost::filesystem::remove: Directory not empty [system:39]: \"3D\"\n",
    ] {
        assert!(detect(Some(6), altered).is_none(), "{altered:?}");
    }
}

#[test]
fn incident_line_names_test_lane_attempt_and_outcome() {
    assert_eq!(
        incident_line(IncidentLine {
            test: "suite::case",
            lane: "seeded",
            attempt: 1,
            next_attempt: Some(2),
            outcome: "rerun",
            signal: Some(6),
            exit_code: None,
            leftover_backup_path: Some(std::path::Path::new("/tmp/backup#1234#3")),
        }),
        "ORACLE_INCIDENT test=suite::case lane=seeded attempt=1 next_attempt=2 outcome=rerun signal=6 exit_code=none leftover_backup_path=/tmp/backup#1234#3"
    );
    assert_eq!(
        incident_line(IncidentLine {
            test: "suite::case",
            lane: "official",
            attempt: 3,
            next_attempt: None,
            outcome: "exhausted",
            signal: Some(6),
            exit_code: Some(-52),
            leftover_backup_path: None,
        }),
        "ORACLE_INCIDENT test=suite::case lane=official attempt=3 next_attempt=none outcome=exhausted signal=6 exit_code=-52 leftover_backup_path=none"
    );
}

#[test]
fn recorded_incident_reruns_and_moves_only_final_attempt_files() {
    let temp = tempfile::tempdir().unwrap();
    let artifact = temp.path().join("artifact");
    let cwd = temp.path().join("cwd");
    fs::create_dir_all(&artifact).unwrap();
    fs::create_dir_all(cwd.join("out")).unwrap();
    fs::write(cwd.join("input.3mf"), b"input").unwrap();
    fs::write(cwd.join("out/keep"), b"keep").unwrap();
    let argv = args(&["--slice", "1", "--outputdir", "out", "input.3mf"]);
    let mut seen = Vec::new();
    let result = run_capped(&config(&artifact, &cwd, &argv), |plan, attempt| {
        seen.push((plan.cwd.clone(), plan.tmp.clone()));
        assert!(plan.cwd.is_dir() && plan.tmp.is_dir());
        fs::create_dir_all(plan.cwd.join("out")).unwrap();
        if attempt < 3 {
            fs::write(
                plan.cwd.join("out/plate_1.gcode"),
                format!("stale-{attempt}"),
            )
            .unwrap();
            fs::write(
                plan.cwd.join("result.json"),
                format!("stale-report-{attempt}"),
            )
            .unwrap();
            if attempt == 1 {
                let backup = plan
                    .tmp
                    .join("orcaslicer_1000/orcaslicer_model/Wed_Dec_16/09_50_35#1234#3");
                fs::create_dir_all(&backup).unwrap();
                fs::write(backup.join("lock.txt"), b"1234").unwrap();
            }
            AttemptResult {
                value: (),
                pid: 1233 + attempt as u32,
                signal: Some(6),
                exit_code: None,
                stdout: if attempt == 1 {
                    STDOUT_52.to_vec()
                } else {
                    Vec::new()
                },
                stderr: if attempt == 1 {
                    abort_with_warning()
                } else {
                    STDERR_ABORT.to_vec()
                },
            }
        } else {
            fs::create_dir(plan.cwd.join("data")).unwrap();
            fs::write(plan.cwd.join("out/plate_1.gcode"), b"clean gcode").unwrap();
            fs::write(plan.cwd.join("result.json"), b"clean report").unwrap();
            AttemptResult {
                value: (),
                pid: 1236,
                signal: None,
                exit_code: Some(0),
                stdout: b"clean stdout\0\n".to_vec(),
                stderr: b"clean stderr\0\n".to_vec(),
            }
        }
    })
    .unwrap();
    assert_eq!(seen.len(), 3);
    for (index, (attempt_cwd, attempt_tmp)) in seen.iter().enumerate() {
        let base = artifact
            .join("attempts")
            .join(format!("attempt-{}", index + 1));
        assert!(attempt_cwd.starts_with(&base), "{attempt_cwd:?}");
        assert!(attempt_tmp.starts_with(&base), "{attempt_tmp:?}");
    }
    assert!(seen[0].0 != seen[1].0 && seen[1].0 != seen[2].0 && seen[0].0 != seen[2].0);
    assert_eq!(
        fs::read(seen[0].0.join("out/plate_1.gcode")).unwrap(),
        b"stale-1"
    );
    assert_eq!(
        fs::read(seen[1].0.join("out/plate_1.gcode")).unwrap(),
        b"stale-2"
    );
    assert!(!seen[2].0.join("out/plate_1.gcode").exists());
    assert!(fs::read_dir(&seen[1].1).unwrap().next().is_none());
    assert_eq!(result.value, ());
    assert_eq!(result.attempt, 3);
    assert_eq!(result.attempt_root, artifact.join("attempts/attempt-3"));
    assert_eq!(result.signal, None);
    assert_eq!(result.exit_code, Some(0));
    assert_eq!(result.stdout, b"clean stdout\0\n");
    assert_eq!(result.stderr, b"clean stderr\0\n");
    assert_eq!(
        fs::read(cwd.join("out/plate_1.gcode")).unwrap(),
        b"clean gcode"
    );
    assert_eq!(fs::read(cwd.join("result.json")).unwrap(), b"clean report");
    assert!(cwd.join("data").is_dir());
    assert_eq!(fs::read(cwd.join("out/keep")).unwrap(), b"keep");
    assert_eq!(fs::read(cwd.join("input.3mf")).unwrap(), b"input");
    let marker = marker(&artifact);
    assert_eq!(marker["schema"], "native-cleanup-abort-rerun-v1");
    assert_eq!(marker["test"], "suite::native_cleanup_abort_tests::replay");
    assert_eq!(marker["lane"], "seeded");
    assert_eq!(marker["max_attempts"], MAX_NATIVE_ATTEMPTS);
    let attempts = marker["attempts"].as_array().unwrap();
    assert_eq!(attempts.len(), 3);
    assert_eq!(attempts[0]["attempt"], 1);
    assert_eq!(attempts[0]["incident"], true);
    assert_eq!(attempts[0]["signal"], 6);
    assert!(attempts[0]["exit_code"].is_null());
    assert!(
        attempts[0]["leftover_backup_path"]
            .as_str()
            .unwrap()
            .contains("#1234#3")
    );
    assert_eq!(attempts[0]["outcome"], "rerun");
    assert_eq!(attempts[1]["attempt"], 2);
    assert_eq!(attempts[1]["incident"], true);
    assert!(attempts[1]["leftover_backup_path"].is_null());
    assert_eq!(attempts[1]["outcome"], "rerun");
    assert_eq!(attempts[2]["attempt"], 3);
    assert_eq!(attempts[2]["incident"], false);
    assert!(attempts[2]["signal"].is_null());
    assert_eq!(attempts[2]["exit_code"], 0);
    assert!(attempts[2]["leftover_backup_path"].is_null());
    assert_eq!(attempts[2]["outcome"], "complete");
}

#[test]
fn missing_flush_incident_is_retried_and_final_streams_are_verbatim() {
    let temp = tempfile::tempdir().unwrap();
    let artifact = temp.path().join("artifact");
    let cwd = temp.path().join("cwd");
    fs::create_dir_all(&artifact).unwrap();
    fs::create_dir_all(&cwd).unwrap();
    let argv = args(&["--slice", "1", "--outputdir", "out"]);
    let mut calls = 0;
    let result = run_capped(&config(&artifact, &cwd, &argv), |plan, _| {
        calls += 1;
        if calls == 1 {
            AttemptResult {
                value: (),
                pid: 9,
                signal: Some(6),
                exit_code: None,
                stdout: Vec::new(),
                stderr: abort_with_warning(),
            }
        } else {
            fs::create_dir_all(plan.cwd.join("out")).unwrap();
            fs::write(plan.cwd.join("out/plate_1.gcode"), b"fresh").unwrap();
            AttemptResult {
                value: (),
                pid: 10,
                signal: None,
                exit_code: Some(0),
                stdout: b"final stdout\0\r\n".to_vec(),
                stderr: b"final warning bytes\n".to_vec(),
            }
        }
    })
    .unwrap();
    assert_eq!(calls, 2);
    assert_eq!(result.attempt, 2);
    assert_eq!(result.stdout, b"final stdout\0\r\n");
    assert_eq!(result.stderr, b"final warning bytes\n");
    assert_eq!(fs::read(cwd.join("out/plate_1.gcode")).unwrap(), b"fresh");
    let marker = marker(&artifact);
    let attempts = marker["attempts"].as_array().unwrap();
    assert_eq!(attempts.len(), 2);
    assert_eq!(attempts[0]["incident"], true);
    assert_eq!(attempts[0]["outcome"], "rerun");
    assert_eq!(attempts[1]["incident"], false);
    assert_eq!(attempts[1]["outcome"], "complete");
}

#[test]
fn cap_exhaustion_records_all_attempts_and_does_not_materialize() {
    let temp = tempfile::tempdir().unwrap();
    let artifact = temp.path().join("artifact");
    let cwd = temp.path().join("cwd");
    fs::create_dir_all(&artifact).unwrap();
    fs::create_dir_all(&cwd).unwrap();
    let argv = args(&["--slice", "1", "--outputdir", "out"]);
    let mut calls = 0;
    let result = run_capped(&config(&artifact, &cwd, &argv), |plan, attempt| {
        calls += 1;
        fs::create_dir_all(plan.cwd.join("out")).unwrap();
        fs::write(
            plan.cwd.join("out/plate_1.gcode"),
            format!("stale-{attempt}"),
        )
        .unwrap();
        AttemptResult {
            value: (),
            pid: 200 + attempt as u32,
            signal: Some(6),
            exit_code: None,
            stdout: STDOUT_52.to_vec(),
            stderr: STDERR_ABORT.to_vec(),
        }
    });
    let (last, marker_path) = match result {
        Ok(_) => panic!("three incidents must exhaust the cap"),
        Err(RunError::Exhausted { last, marker }) => (last, marker),
        Err(RunError::Setup { detail, .. }) => panic!("unexpected setup error: {detail}"),
    };
    assert_eq!(calls, MAX_NATIVE_ATTEMPTS);
    assert_eq!(last.pid, 203);
    assert_eq!(last.signal, Some(6));
    assert_eq!(last.stdout, STDOUT_52);
    assert_eq!(last.stderr, STDERR_ABORT);
    assert_eq!(marker_path, artifact.join(MARKER_FILE));
    assert!(!cwd.join("out/plate_1.gcode").exists());
    let marker = marker(&artifact);
    let attempts = marker["attempts"].as_array().unwrap();
    assert_eq!(attempts.len(), 3);
    assert_eq!(attempts[0]["outcome"], "rerun");
    assert_eq!(attempts[1]["outcome"], "rerun");
    assert_eq!(attempts[2]["outcome"], "exhausted");
    assert!(attempts.iter().all(|attempt| attempt["incident"] == true
        && attempt["signal"] == 6
        && attempt["exit_code"].is_null()));
}

#[test]
fn non_signature_failures_are_not_rerun() {
    let exception_only =
        b"terminate called after throwing an instance of 'boost::filesystem::filesystem_error'\n";
    let message_only =
        b"  what():  boost::filesystem::remove: Directory not empty [system:39]: \"3D\"\n";
    let altered = b"terminate called after throwing an instance of 'std::runtime_error'\n  what():  boost::filesystem::remove: Directory not empty [system:39]: \"3D\"\n";
    type NonIncidentCase = (Option<i32>, Option<i32>, Vec<u8>, Vec<u8>);
    let cases: Vec<NonIncidentCase> = vec![
        (None, Some(1), STDOUT_52.to_vec(), STDERR_ABORT.to_vec()),
        (Some(11), None, STDOUT_52.to_vec(), STDERR_ABORT.to_vec()),
        (Some(6), None, STDOUT_52.to_vec(), exception_only.to_vec()),
        (Some(6), None, STDOUT_52.to_vec(), message_only.to_vec()),
        (Some(6), None, STDOUT_52.to_vec(), altered.to_vec()),
        (Some(6), None, Vec::new(), b"terminate called after throwing an instance of 'boost::filesystem::filesystem_error'\n  what():  boost::filesystem::remove: Directory not empty [system:39]: \"3D/Objects\"\n".to_vec()),
        (Some(6), None, Vec::new(), abort_with_warning()[WARNING.len() + 6..].to_vec()),
        (None, Some(3), b"plain stdout".to_vec(), b"plain stderr".to_vec()),
    ];
    for (signal, exit_code, stdout, stderr) in cases {
        let temp = tempfile::tempdir().unwrap();
        let artifact = temp.path().join("artifact");
        let cwd = temp.path().join("cwd");
        fs::create_dir_all(&artifact).unwrap();
        fs::create_dir_all(&cwd).unwrap();
        let argv = args(&["--slice", "1", "--outputdir", "out"]);
        let mut calls = 0;
        let result = run_capped(&config(&artifact, &cwd, &argv), |plan, _| {
            calls += 1;
            fs::create_dir_all(plan.cwd.join("out")).unwrap();
            fs::write(plan.cwd.join("out/plate_1.gcode"), b"nonincident").unwrap();
            AttemptResult {
                value: (),
                pid: 77,
                signal,
                exit_code,
                stdout: stdout.clone(),
                stderr: stderr.clone(),
            }
        });
        let success = match result {
            Ok(success) => success,
            Err(_) => panic!("non-incident failure must not rerun"),
        };
        assert_eq!(calls, 1);
        assert_eq!(success.attempt, 1);
        assert_eq!(success.signal, signal);
        assert_eq!(success.exit_code, exit_code);
        assert_eq!(success.stdout, stdout);
        assert_eq!(success.stderr, stderr);
        assert!(!artifact.join(MARKER_FILE).exists());
        assert_eq!(
            fs::read(cwd.join("out/plate_1.gcode")).unwrap(),
            b"nonincident"
        );
        assert!(!artifact.join("attempts/attempt-2").exists());
    }
}
