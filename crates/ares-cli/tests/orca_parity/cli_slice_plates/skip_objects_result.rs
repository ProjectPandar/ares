use std::{ffi::OsString, fs, path::Path};

use super::super::cli_no_check::{inventory, run};
use super::PROJECT;
use crate::{artifacts, native_wall_clock::result_comparison_bytes, runner::OrcaRunner};

fn verify(selection: &str) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = tempfile::Builder::new()
        .prefix(&format!("skip-objects-result-s{selection}-"))
        .tempdir_in(artifacts::root_from_env().unwrap())
        .unwrap()
        .keep();
    let input = root.join("two-plates.3mf");
    fs::write(&input, PROJECT).unwrap();
    let argv: [OsString; 7] = [
        "--skip-objects".into(),
        "15".into(),
        "--slice".into(),
        selection.into(),
        "--outputdir".into(),
        "out".into(),
        input.into_os_string(),
    ];
    let native = run(runner.bin(), &root, "native", &argv);
    assert_eq!(native.status.code(), Some(196), "{root:?}");
    let ares = run(Path::new(env!("CARGO_BIN_EXE_ares")), &root, "ares", &argv);
    assert_eq!(ares.status.code(), native.status.code(), "{root:?}");
    assert_eq!(ares.stdout, native.stdout, "{root:?}");
    assert_eq!(ares.stderr, native.stderr, "{root:?}");
    assert_eq!(
        inventory(&root.join("ares/cwd/out")),
        inventory(&root.join("native/cwd/out")),
        "{root:?}"
    );
    assert_eq!(
        result_comparison_bytes(&fs::read(root.join("ares/cwd/out/result.json")).unwrap()),
        result_comparison_bytes(&fs::read(root.join("native/cwd/out/result.json")).unwrap()),
        "result.json: {root:?}"
    );
}

#[test]
fn skip_all_on_later_plate_retains_prior_plate_summary_fields() {
    verify("0");
}

#[test]
fn skip_all_on_selected_plate_keeps_zero_summary_fields() {
    verify("2");
}
