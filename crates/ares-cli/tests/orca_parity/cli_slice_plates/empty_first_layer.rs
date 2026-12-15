use std::{ffi::OsString, fs, path::Path};

use serde_json::Value;

use crate::{
    case_support::cli_no_check::{inventory, run},
    native_wall_clock::result_comparison_bytes,
    runner::{OrcaRunner, repo_root},
};

#[test]
fn selected_plate_reports_lifted_object() {
    verify("drop-lifted", "1", 1);
}

#[test]
fn all_plates_report_lifted_object() {
    verify("drop-lifted", "0", 1);
}

#[test]
fn selected_plate_reports_one_floating_object() {
    verify("printable-auto-drop-floating-one", "1", 1);
}

#[test]
fn all_plates_report_one_floating_object() {
    verify("printable-auto-drop-floating-one", "0", 1);
}

#[test]
fn selected_plate_reports_both_floating_objects() {
    verify("printable-auto-drop-floating-two", "1", 2);
}

#[test]
fn all_plates_report_both_floating_objects() {
    verify("printable-auto-drop-floating-two", "0", 2);
}

fn verify(stem: &str, selection: &str, count: usize) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = runner
        .work_dir()
        .join(format!("empty-first-layer-{stem}-{selection}"));
    let source = repo_root().join(format!("tests/parity/planar-cut/{stem}.3mf"));
    let save = run(
        runner.bin(),
        &root,
        "resave",
        &["--export-3mf".into(), "saved.3mf".into(), source.into()],
    );
    assert!(save.status.success(), "{root:?} {save:?}");
    let argv: [OsString; 5] = [
        "--slice".into(),
        selection.into(),
        "--outputdir".into(),
        "out".into(),
        root.join("resave/cwd/saved.3mf").into(),
    ];
    let native = run(runner.bin(), &root, "native", &argv);
    assert_eq!(native.status.code(), Some(156), "{root:?}");
    let stderr = std::str::from_utf8(&native.stderr).unwrap();
    assert_eq!(stderr.lines().count(), count, "{root:?}");
    for line in stderr.lines() {
        assert!(line.contains("empty first layer"), "{root:?} {line}");
    }
    let expected = report(&root.join("native/cwd/out"), stderr);

    let ares = run(Path::new(env!("CARGO_BIN_EXE_ares")), &root, "ares", &argv);
    assert_eq!(ares.status.code(), native.status.code(), "{root:?}");
    assert_eq!(ares.stdout, native.stdout, "{root:?}");
    assert_eq!(ares.stderr, native.stderr, "{root:?}");
    assert_eq!(
        report(&root.join("ares/cwd/out"), stderr),
        expected,
        "{root:?}"
    );
}

fn report(out: &Path, stderr: &str) -> Vec<u8> {
    assert_eq!(inventory(out), ["result.json"], "{out:?}");
    let bytes = fs::read(out.join("result.json")).unwrap();
    let result: Value = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(result["plate_index"], 1, "{out:?}");
    assert_eq!(result["return_code"], -100, "{out:?}");
    assert_eq!(
        result["error_string"],
        stderr.strip_suffix('\n').unwrap(),
        "{out:?}"
    );
    assert!(result.get("sliced_plates").is_none(), "{out:?}");
    // OrcaSlicer.cpp:258–259,6294,8127 measures preparation but has yet to set export_time.
    assert!(result["prepare_time"].is_u64(), "{out:?}");
    assert!(result["export_time"].is_u64(), "{out:?}");
    result_comparison_bytes(&bytes)
}
