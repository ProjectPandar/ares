use std::{ffi::OsString, fs, path::Path};

use serde_json::Value;

use super::{OrcaRunner, compare_ordered_bytes_generator_only};
use crate::{
    artifacts, case_support::cli_no_check::run, native_environment,
    native_wall_clock::result_comparison_bytes, runner::repo_root,
};

const MK4: &str = "tests/parity/adaptive-cubic-bodies/mk4-stock.3mf";
const TWO_PLATES: &str = "tests/parity/custom-gcode-overview/two-plates.3mf";

#[test]
fn saved_repetitions_noop_values_match_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        native_environment::skipped("saved repetitions Native unavailable");
        return;
    };
    let root = root("saved-repetitions-noop-");
    let saved = stage(&root, "saved.3mf", MK4);
    for count in ["0", "1", "-1"] {
        let flags: Vec<OsString> = ["--repetitions", count]
            .into_iter()
            .map(OsString::from)
            .collect();
        assert_success(
            &runner,
            &saved,
            &root.join(format!("noop-{count}")),
            "1",
            &flags,
        );
    }
}

#[test]
fn saved_repetitions_duplicate_instances_match_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        native_environment::skipped("saved repetitions Native unavailable");
        return;
    };
    let root = root("saved-repetitions-");
    let mk4 = stage(&root, "mk4.3mf", MK4);
    for count in ["2", "3"] {
        let flags: Vec<OsString> = ["--repetitions", count]
            .into_iter()
            .map(OsString::from)
            .collect();
        let case = root.join(format!("mk4-rep-{count}"));
        let report = assert_success(&runner, &mk4, &case, "1", &flags);
        assert_eq!(report["sliced_count"], count, "report at {case:?}");
    }
    let two = stage(&root, "two.3mf", TWO_PLATES);
    let flags: Vec<OsString> = vec!["--repetitions".into(), "2".into()];
    let case = root.join("two-rep-2");
    let report = assert_success(&runner, &two, &case, "2", &flags);
    assert_eq!(report["sliced_count"], "2", "report at {case:?}");
}

#[test]
fn saved_repetitions_rejections_match_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        native_environment::skipped("saved repetitions Native unavailable");
        return;
    };
    let root = root("saved-repetitions-reject-");
    let mk4 = stage(&root, "mk4.3mf", MK4);
    let two = stage(&root, "two.3mf", TWO_PLATES);
    let active: Vec<OsString> = vec!["--repetitions".into(), "2".into()];
    for (name, saved, slice) in [
        ("mk4-slice-all", &mk4, "0"),
        ("mk4-invalid-plate", &mk4, "2"),
        ("two-slice-all", &two, "0"),
        ("two-invalid-plate", &two, "3"),
    ] {
        let case = root.join(name);
        let report = assert_failure(&runner, saved, &case, slice, &active);
        assert_eq!(report["return_code"], -2, "report at {case:?}");
    }
}

#[test]
fn saved_repetitions_skip_interactions_match_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        native_environment::skipped("saved repetitions Native unavailable");
        return;
    };
    let root = root("saved-repetitions-skip-");
    let saved = stage(&root, "saved.3mf", MK4);
    let unmatched: Vec<OsString> = ["--repetitions", "2", "--skip-objects", "0"]
        .into_iter()
        .map(OsString::from)
        .collect();
    let case = root.join("unmatched");
    let report = assert_success(&runner, &saved, &case, "1", &unmatched);
    assert_eq!(report["sliced_count"], "2", "report at {case:?}");
    let matching: Vec<OsString> = ["--repetitions", "2", "--skip-objects", "22"]
        .into_iter()
        .map(OsString::from)
        .collect();
    let case = root.join("matching");
    let report = assert_failure(&runner, &saved, &case, "1", &matching);
    assert_eq!(report["return_code"], -50, "report at {case:?}");
}

fn root(prefix: &str) -> std::path::PathBuf {
    tempfile::Builder::new()
        .prefix(prefix)
        .tempdir_in(artifacts::root_from_env().unwrap())
        .unwrap()
        .keep()
}

fn stage(root: &Path, name: &str, fixture: &str) -> std::path::PathBuf {
    let path = root.join(name);
    fs::copy(repo_root().join(fixture), &path).unwrap();
    path
}

fn argv(saved: &Path, slice: &str, flags: &[OsString]) -> Vec<OsString> {
    ["--slice", slice, "--outputdir", "out"]
        .into_iter()
        .map(OsString::from)
        .chain(flags.iter().cloned())
        .chain([saved.as_os_str().to_owned()])
        .collect()
}

fn run_pair(
    runner: &OrcaRunner,
    saved: &Path,
    case_root: &Path,
    slice: &str,
    flags: &[OsString],
) -> ((std::process::Output, std::process::Output), Vec<OsString>) {
    let argv = argv(saved, slice, flags);
    let native = run(runner.bin(), case_root, "native", &argv);
    let ares = run(
        Path::new(env!("CARGO_BIN_EXE_ares")),
        case_root,
        "ares",
        &argv,
    );
    ((native, ares), argv)
}

fn assert_success(
    runner: &OrcaRunner,
    saved: &Path,
    case_root: &Path,
    slice: &str,
    flags: &[OsString],
) -> Value {
    let ((native, ares), _) = run_pair(runner, saved, case_root, slice, flags);
    assert_eq!(
        ares.status.code(),
        native.status.code(),
        "exit differs at {case_root:?}"
    );
    assert_eq!(
        ares.status.code(),
        Some(0),
        "saved repetition failed at {case_root:?}: {}",
        String::from_utf8_lossy(&ares.stderr)
    );
    let native_cwd = case_root.join("native/cwd");
    let ares_cwd = case_root.join("ares/cwd");
    assert_equal_inventory(&native_cwd.join("out"), &ares_cwd.join("out"), case_root);
    assert_equal_logs(&native_cwd, &ares_cwd, case_root);
    let native_report = fs::read(native_cwd.join("out/result.json")).unwrap();
    let ares_report = fs::read(ares_cwd.join("out/result.json")).unwrap();
    assert_eq!(
        result_comparison_bytes(&ares_report),
        result_comparison_bytes(&native_report),
        "report differs at {case_root:?}"
    );
    let native_gcode = fs::read(native_cwd.join(format!("out/plate_{slice}.gcode"))).unwrap();
    let ares_gcode = fs::read(ares_cwd.join(format!("out/plate_{slice}.gcode"))).unwrap();
    compare_ordered_bytes_generator_only(&native_gcode, &ares_gcode)
        .unwrap_or_else(|difference| panic!("G-code differs at {case_root:?}: {difference}"));
    serde_json::from_slice(&ares_report).unwrap()
}

fn assert_failure(
    runner: &OrcaRunner,
    saved: &Path,
    case_root: &Path,
    slice: &str,
    flags: &[OsString],
) -> Value {
    let ((native, ares), _) = run_pair(runner, saved, case_root, slice, flags);
    assert_eq!(
        ares.status.code(),
        native.status.code(),
        "exit differs at {case_root:?}"
    );
    let native_cwd = case_root.join("native/cwd");
    let ares_cwd = case_root.join("ares/cwd");
    assert_equal_inventory(&native_cwd.join("out"), &ares_cwd.join("out"), case_root);
    assert_equal_logs(&native_cwd, &ares_cwd, case_root);
    let native_report = fs::read(native_cwd.join("out/result.json")).unwrap();
    let ares_report = fs::read(ares_cwd.join("out/result.json")).unwrap();
    assert_eq!(
        result_comparison_bytes(&ares_report),
        result_comparison_bytes(&native_report),
        "report differs at {case_root:?}"
    );
    serde_json::from_slice(&ares_report).unwrap()
}

fn assert_equal_inventory(native: &Path, ares: &Path, case_root: &Path) {
    assert_eq!(
        inventory(ares),
        inventory(native),
        "inventory differs at {case_root:?}"
    );
}

fn assert_equal_logs(native_cwd: &Path, ares_cwd: &Path, case_root: &Path) {
    let native_log = fs::read(native_cwd.join("00000.log")).ok();
    let ares_log = fs::read(ares_cwd.join("00000.log")).ok();
    assert_eq!(ares_log, native_log, "log differs at {case_root:?}");
}

fn inventory(dir: &Path) -> Vec<String> {
    let mut names: Vec<String> = fs::read_dir(dir)
        .unwrap()
        .map(|entry| entry.unwrap().file_name().into_string().unwrap())
        .collect();
    names.sort();
    names
}
