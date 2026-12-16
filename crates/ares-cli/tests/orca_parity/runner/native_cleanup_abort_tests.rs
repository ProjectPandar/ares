use std::fs;

use serde_json::Value;

use super::{RecordInput, detect, find_backup_path, record};

const STDOUT_52: &[u8] = b"run found error, return -52, exit...\n";
const STDOUT_64: &[u8] = b"run found error, return -64, exit...\n";
const STDERR_ABORT: &[u8] = concat!(
    "terminate called after throwing an instance of 'boost::filesystem::filesystem_error'\n",
    "  what():  boost::filesystem::remove: Directory not empty [system:39]: \"3D\"\n"
)
.as_bytes();
const STDOUT_WARNING_PREFIX: &[u8] =
    b"cube is too close to exclusion area. There may be collisions when printing.\n\n";

fn abort_with_warning() -> Vec<u8> {
    let mut stderr = STDOUT_WARNING_PREFIX.to_vec();
    stderr.extend_from_slice(STDERR_ABORT);
    stderr
}

#[test]
fn recorded_partial_volume_incident_reconstructs_exit() {
    let detected = detect(Some(6), STDOUT_52, STDERR_ABORT).unwrap();
    assert_eq!(detected.signal, 6);
    assert_eq!(detected.return_code, Some(-52));
    assert_eq!(detected.reconstructed_code, Some(204));
    assert!(detected.stdout.is_empty());
    assert!(detected.stderr.is_empty());
}

#[test]
fn recorded_warning_incident_reconstructs_exit_and_keeps_warning() {
    let stderr = abort_with_warning();
    let detected = detect(Some(6), STDOUT_64, &stderr).unwrap();
    assert_eq!(detected.signal, 6);
    assert_eq!(detected.return_code, Some(-64));
    assert_eq!(detected.reconstructed_code, Some(192));
    assert!(detected.stdout.is_empty());
    assert_eq!(detected.stderr, STDOUT_WARNING_PREFIX);
}

#[test]
fn recorded_missing_flush_incident_is_not_reconstructed() {
    let detected = detect(Some(6), b"", STDERR_ABORT).unwrap();
    assert_eq!(detected.signal, 6);
    assert_eq!(detected.return_code, None);
    assert_eq!(detected.reconstructed_code, None);
    assert!(detected.stdout.is_empty());
    assert!(detected.stderr.is_empty());
}

#[test]
fn record_writes_marker_with_reconstructed_code_and_backup_path() {
    let root = tempfile::tempdir().unwrap();
    let artifact = root.path().join("native");
    fs::create_dir_all(&artifact).unwrap();
    let tmp = root.path().join("tmp");
    let backup = tmp.join("orcaslicer_1000/orcaslicer_model/Wed_Dec_16/09_50_35#2695742#3");
    fs::create_dir_all(&backup).unwrap();
    fs::write(backup.join("lock.txt"), b"2695742").unwrap();
    let report = b"recorded report bytes";
    let log = b"recorded log bytes";
    fs::write(artifact.join("result.json"), report).unwrap();
    fs::write(artifact.join("00000.log"), log).unwrap();

    let handled = record(RecordInput {
        artifact_dir: &artifact,
        tmp_root: &tmp,
        pid: 2695742,
        signal: Some(6),
        stdout: STDOUT_52,
        stderr: STDERR_ABORT,
    })
    .unwrap();
    assert_eq!(handled.detection.return_code, Some(-52));
    assert_eq!(handled.detection.reconstructed_code, Some(204));
    assert_eq!(handled.backup_path.as_deref(), Some(backup.as_path()));
    assert!(handled.line.starts_with("ORACLE_INCIDENT "));
    assert_eq!(handled.line.lines().count(), 1);
    assert!(handled.line.contains("signal=6"));
    assert!(handled.line.contains("return_code=-52"));
    assert!(handled.line.contains("reconstructed_code=204"));
    assert!(handled.line.contains(&backup.display().to_string()));

    let marker: Value =
        serde_json::from_slice(&fs::read(artifact.join("oracle-incident.json")).unwrap()).unwrap();
    assert_eq!(marker["signal"], 6);
    assert_eq!(marker["return_code"], -52);
    assert_eq!(marker["reconstructed_code"], 204);
    assert_eq!(marker["leftover_backup_path"], backup.display().to_string());
    assert_eq!(fs::read(artifact.join("result.json")).unwrap(), report);
    assert_eq!(fs::read(artifact.join("00000.log")).unwrap(), log);
}

#[test]
fn record_missing_flush_writes_null_codes_and_loud_line() {
    let root = tempfile::tempdir().unwrap();
    let artifact = root.path().join("native");
    fs::create_dir_all(&artifact).unwrap();
    let tmp = root.path().join("tmp");
    fs::create_dir_all(&tmp).unwrap();

    let handled = record(RecordInput {
        artifact_dir: &artifact,
        tmp_root: &tmp,
        pid: 42,
        signal: Some(6),
        stdout: b"",
        stderr: STDERR_ABORT,
    })
    .unwrap();
    assert_eq!(handled.detection.signal, 6);
    assert_eq!(handled.detection.return_code, None);
    assert_eq!(handled.detection.reconstructed_code, None);
    assert_eq!(handled.backup_path, None);
    assert!(handled.line.starts_with("ORACLE_INCIDENT "));
    assert!(handled.line.contains("signal=6"));
    assert!(handled.line.contains("return_code=missing"));
    assert!(handled.line.contains("reconstructed_code=missing"));
    assert!(handled.line.contains("leftover_backup_path=none"));

    let marker: Value =
        serde_json::from_slice(&fs::read(artifact.join("oracle-incident.json")).unwrap()).unwrap();
    assert_eq!(marker["signal"], 6);
    assert!(marker["return_code"].is_null());
    assert!(marker["reconstructed_code"].is_null());
    assert!(marker["leftover_backup_path"].is_null());
}

#[test]
fn backup_path_search_matches_only_the_child_pid() {
    let root = tempfile::tempdir().unwrap();
    let backup = root
        .path()
        .join("orcaslicer_1000/orcaslicer_model/Wed_Dec_16/09_50_35#2695742#3");
    fs::create_dir_all(&backup).unwrap();
    fs::write(backup.join("lock.txt"), b"2695742").unwrap();
    assert_eq!(
        find_backup_path(root.path(), 2695742).as_deref(),
        Some(backup.as_path())
    );
    assert_eq!(find_backup_path(root.path(), 2695743), None);
}

#[test]
fn normal_exit_or_wrong_signal_is_not_an_incident() {
    assert!(detect(None, STDOUT_52, STDERR_ABORT).is_none());
    assert!(detect(Some(11), STDOUT_52, STDERR_ABORT).is_none());
}

#[test]
fn signal_requires_both_exact_abort_lines() {
    let exception_only =
        b"terminate called after throwing an instance of 'boost::filesystem::filesystem_error'\n";
    let message_only =
        b"  what():  boost::filesystem::remove: Directory not empty [system:39]: \"3D\"\n";
    assert!(detect(Some(6), STDOUT_52, exception_only).is_none());
    assert!(detect(Some(6), STDOUT_52, message_only).is_none());
    assert!(detect(Some(6), STDOUT_52, b"").is_none());
    assert!(detect(Some(6), b"", STDERR_ABORT).is_some());
}

#[test]
fn altered_abort_lines_are_not_an_incident() {
    for stderr in [
        b"terminate called after throwing an instance of 'std::runtime_error'\n  what():  boost::filesystem::remove: Directory not empty [system:39]: \"3D\"\n".to_vec(),
        b"terminate called after throwing an instance of 'boost::filesystem::filesystem_error'\n  what():  boost::filesystem::remove: Directory not empty [system:2]: \"3D\"\n".to_vec(),
        b"terminate called after throwing an instance of 'boost::filesystem::filesystem_error'\n  what():  boost::filesystem::remove: Directory not empty [system:39]: \"3D/Objects\"\n".to_vec(),
        b"terminate called after throwing an instance of 'boost::filesystem::filesystem_error'\n  what():  boost::filesystem::remove: Directory not empty [system:39]: \"3D\" extra\n".to_vec(),
        b"prefix terminate called after throwing an instance of 'boost::filesystem::filesystem_error'\n  what():  boost::filesystem::remove: Directory not empty [system:39]: \"3D\"\n".to_vec(),
        b"terminate called after throwing an instance of 'boost::filesystem::filesystem_error' suffix\n  what():  boost::filesystem::remove: Directory not empty [system:39]: \"3D\"\n".to_vec(),
    ] {
        assert!(detect(Some(6), STDOUT_52, &stderr).is_none(), "{stderr:?}");
    }
}

#[test]
fn malformed_or_nonfinal_flush_line_is_unreconstructable_incident() {
    for stdout in [
        b"".to_vec(),
        b"run found error, return , exit...\n".to_vec(),
        b"run found error, return x, exit...\n".to_vec(),
        b"run found error, return -52; exit...\n".to_vec(),
        b"run found error, return +52, exit...\n".to_vec(),
        b"run found error, return 052, exit...\n".to_vec(),
        b"run found error, return -52, exit...\nextra\n".to_vec(),
        b"run found error, return -52, exit...\n\n".to_vec(),
    ] {
        let detected = detect(Some(6), &stdout, STDERR_ABORT).unwrap();
        assert_eq!(detected.return_code, None, "{stdout:?}");
        assert_eq!(detected.reconstructed_code, None, "{stdout:?}");
        assert_eq!(detected.stdout, stdout);
        assert!(detected.stderr.is_empty());
    }
}

#[test]
fn unrelated_stream_bytes_are_preserved() {
    let stdout = b"before\nrun found error, return -52, exit...\n";
    let stderr = b"before warning\n\nterminate called after throwing an instance of 'boost::filesystem::filesystem_error'\nmiddle line\n  what():  boost::filesystem::remove: Directory not empty [system:39]: \"3D\"\nafter warning\n";
    let detected = detect(Some(6), stdout, stderr).unwrap();
    assert_eq!(detected.stdout, b"before\n");
    assert_eq!(
        detected.stderr,
        b"before warning\n\nmiddle line\nafter warning\n"
    );
}
