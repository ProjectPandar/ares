use std::{ffi::OsString, fs, path::Path};

use serde_json::Value;

use super::{OrcaRunner, compare_ordered_bytes_generator_only, saved_force_arrange::stage};
use crate::{
    artifacts, case_support::cli_no_check::run, native_environment,
    native_wall_clock::result_comparison_bytes, runner::repo_root,
};

#[test]
fn saved_clone_and_filament_id_admission_matches_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        native_environment::skipped("saved clone/filament-id Native unavailable");
        return;
    };
    let root = stage_root("saved-clone-filament-ids-", runner.bin());
    let saved = root.join("saved.3mf");
    let preset = repo_root()
        .join("OrcaSlicer/resources/profiles/Snapmaker/filament/Generic PETG @U1 0.4 nozzle.json")
        .into_os_string();
    let cases: Vec<(&str, Vec<OsString>)> = vec![
        (
            "clone-mismatch",
            vec!["--clone-objects".into(), "2,2".into()],
        ),
        (
            "clone-missing-filaments",
            vec!["--clone-objects".into(), "2".into()],
        ),
        (
            "clone-one-missing-filaments",
            vec!["--clone-objects".into(), "1".into()],
        ),
        (
            "clone-with-filaments",
            vec![
                "--clone-objects".into(),
                "2".into(),
                "--load-filaments".into(),
                preset.clone(),
            ],
        ),
        (
            "load-filament-ids-missing-filaments",
            vec!["--load-filament-ids".into(), "0".into()],
        ),
        (
            "load-filament-ids-mismatch",
            vec![
                "--load-filament-ids".into(),
                "1,2".into(),
                "--load-filaments".into(),
                preset.clone(),
            ],
        ),
        (
            "load-filament-ids-with-filaments",
            vec![
                "--load-filament-ids".into(),
                "1".into(),
                "--load-filaments".into(),
                preset,
            ],
        ),
    ];
    for (name, flags) in cases {
        assert_admission_rejection(&runner, &saved, &root.join(name), &flags);
    }
}

#[test]
fn saved_skip_objects_match_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        native_environment::skipped("saved skip-objects Native unavailable");
        return;
    };
    let root = tempfile::Builder::new()
        .prefix("saved-skip-objects-")
        .tempdir_in(artifacts::root_from_env().unwrap())
        .unwrap()
        .keep();
    fs::copy(
        repo_root().join("tests/parity/adaptive-cubic-bodies/mk4-stock.3mf"),
        root.join("saved.3mf"),
    )
    .unwrap();
    let saved = root.join("saved.3mf");
    for skip in ["0", "1"] {
        let unmatched: Vec<OsString> = vec!["--skip-objects".into(), skip.into()];
        assert_slice_matches(
            &runner,
            &saved,
            &root.join(format!("skip-unmatched-{skip}")),
            &unmatched,
        );
    }
    let matching: Vec<OsString> = vec!["--skip-objects".into(), "22".into()];
    assert_skip_empty(&runner, &saved, &root.join("skip-matching"), &matching);
}

fn stage_root(prefix: &str, native: &Path) -> std::path::PathBuf {
    let root = tempfile::Builder::new()
        .prefix(prefix)
        .tempdir_in(artifacts::root_from_env().unwrap())
        .unwrap()
        .keep();
    stage(native, &root);
    root
}

fn argv(saved: &Path, flags: &[OsString]) -> Vec<OsString> {
    ["--slice", "1", "--outputdir", "out"]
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
    flags: &[OsString],
) -> (std::process::Output, std::process::Output) {
    let argv = argv(saved, flags);
    let native = run(runner.bin(), case_root, "native", &argv);
    let ares = run(
        Path::new(env!("CARGO_BIN_EXE_ares")),
        case_root,
        "ares",
        &argv,
    );
    (native, ares)
}

fn assert_admission_rejection(
    runner: &OrcaRunner,
    saved: &Path,
    case_root: &Path,
    flags: &[OsString],
) {
    let (native, ares) = run_pair(runner, saved, case_root, flags);
    assert_eq!(
        ares.status.code(),
        native.status.code(),
        "admission exit differs at {case_root:?}"
    );
    let native_cwd = case_root.join("native/cwd");
    let ares_cwd = case_root.join("ares/cwd");
    assert_eq!(
        inventory(&ares_cwd.join("out")),
        inventory(&native_cwd.join("out")),
        "admission inventory differs at {case_root:?}"
    );
    let native_log = fs::read(native_cwd.join("00000.log")).unwrap();
    let ares_log = fs::read(ares_cwd.join("00000.log")).unwrap();
    assert_eq!(
        ares_log, native_log,
        "admission log differs at {case_root:?}"
    );
    let mut native_report: Value =
        serde_json::from_slice(&fs::read(native_cwd.join("out/result.json")).unwrap()).unwrap();
    let mut ares_report: Value =
        serde_json::from_slice(&fs::read(ares_cwd.join("out/result.json")).unwrap()).unwrap();
    for field in ["prepare_time", "export_time"] {
        native_report.as_object_mut().unwrap().remove(field);
        ares_report.as_object_mut().unwrap().remove(field);
    }
    assert_eq!(
        ares_report, native_report,
        "admission report differs at {case_root:?}"
    );
}

fn assert_slice_matches(runner: &OrcaRunner, saved: &Path, case_root: &Path, flags: &[OsString]) {
    let (native, ares) = run_pair(runner, saved, case_root, flags);
    assert_eq!(
        ares.status.code(),
        Some(0),
        "saved slice failed at {case_root:?}: {}",
        String::from_utf8_lossy(&ares.stderr)
    );
    assert_eq!(
        ares.status.code(),
        native.status.code(),
        "exit differs at {case_root:?}"
    );
    let native_out = case_root.join("native/cwd/out");
    let ares_out = case_root.join("ares/cwd/out");
    assert_eq!(
        inventory(&ares_out),
        inventory(&native_out),
        "slice inventory differs at {case_root:?}"
    );
    let native_report = fs::read(native_out.join("result.json")).unwrap();
    let ares_report = fs::read(ares_out.join("result.json")).unwrap();
    assert_eq!(
        result_comparison_bytes(&ares_report),
        result_comparison_bytes(&native_report),
        "slice report differs at {case_root:?}"
    );
    let native_gcode = fs::read(native_out.join("plate_1.gcode")).unwrap();
    let ares_gcode = fs::read(ares_out.join("plate_1.gcode")).unwrap();
    compare_ordered_bytes_generator_only(&native_gcode, &ares_gcode).unwrap_or_else(|difference| {
        panic!("saved slice G-code differs at {case_root:?}: {difference}")
    });
}

fn assert_skip_empty(runner: &OrcaRunner, saved: &Path, case_root: &Path, flags: &[OsString]) {
    let (native, ares) = run_pair(runner, saved, case_root, flags);
    assert_eq!(
        ares.status.code(),
        native.status.code(),
        "skip exit differs at {case_root:?}"
    );
    let native_cwd = case_root.join("native/cwd");
    let ares_cwd = case_root.join("ares/cwd");
    assert_eq!(
        inventory(&ares_cwd.join("out")),
        inventory(&native_cwd.join("out")),
        "skip inventory differs at {case_root:?}"
    );
    let native_log = fs::read(native_cwd.join("00000.log")).unwrap();
    let ares_log = fs::read(ares_cwd.join("00000.log")).unwrap();
    assert_eq!(ares_log, native_log, "skip log differs at {case_root:?}");
    let native_report = fs::read(native_cwd.join("out/result.json")).unwrap();
    let ares_report = fs::read(ares_cwd.join("out/result.json")).unwrap();
    assert_eq!(
        result_comparison_bytes(&ares_report),
        result_comparison_bytes(&native_report),
        "skip report differs at {case_root:?}"
    );
}

fn inventory(dir: &Path) -> Vec<String> {
    let mut names: Vec<String> = fs::read_dir(dir)
        .unwrap()
        .map(|entry| entry.unwrap().file_name().into_string().unwrap())
        .collect();
    names.sort();
    names
}
