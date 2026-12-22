use std::{
    ffi::OsString,
    fs,
    path::{Path, PathBuf},
};

use super::normalized_gcode;
use crate::{
    artifacts,
    case_support::{cli_inventory as inventory, cli_run as run},
    load_settings_cli::preset_files,
    native_wall_clock::result_comparison_bytes,
    runner::OrcaRunner,
};

fn case_root(case: &str) -> (OrcaRunner, PathBuf, String, String) {
    let runner = OrcaRunner::from_env().unwrap().expect("ARES_ORCA_BIN");
    let root = tempfile::Builder::new()
        .prefix(&format!("drc-import-{case}-"))
        .tempdir_in(artifacts::root_from_env().unwrap())
        .unwrap()
        .keep();
    let presets = preset_files(&root, "Creality", "Creality Ender-3 0.4 nozzle");
    let settings = presets[..2].join(";");
    let filaments = presets[2..].join(";");
    (runner, root, settings, filaments)
}

fn slice_argv(root: &Path, (settings, filaments): (&str, &str), filename: &str) -> Vec<OsString> {
    let input = root.join(filename);
    [
        "--slice",
        "0",
        "--arrange",
        "0",
        "--outputdir",
        "out",
        "--load-settings",
        settings,
        "--load-filaments",
        filaments,
        input.to_str().unwrap(),
    ]
    .into_iter()
    .map(OsString::from)
    .collect()
}

fn copy_fixture(root: &Path, filename: &str) {
    let source = crate::runner::repo_root()
        .join("tests/parity/drc")
        .join(filename);
    fs::copy(source, root.join(filename)).unwrap();
}

fn assert_slice_matches(runner: &OrcaRunner, root: &Path, argv: &[OsString]) {
    let native = run(runner.bin(), root, "native", argv);
    let native_cwd = root.join("native/cwd");
    assert_eq!(
        native.status.code(),
        Some(0),
        "Native failed at {root:?}: {}",
        String::from_utf8_lossy(&native.stderr)
    );
    assert_eq!(
        inventory(&native_cwd),
        ["out/", "out/plate_1.gcode", "out/result.json"],
        "{root:?}"
    );
    let ares = run(Path::new(env!("CARGO_BIN_EXE_ares")), root, "ares", argv);
    let ares_cwd = root.join("ares/cwd");
    assert_eq!(ares.status.code(), native.status.code(), "{root:?}");
    assert_eq!(ares.stdout, native.stdout, "stdout differs at {root:?}");
    assert_eq!(ares.stderr, native.stderr, "stderr differs at {root:?}");
    assert_eq!(inventory(&ares_cwd), inventory(&native_cwd), "{root:?}");
    let native_report = fs::read(native_cwd.join("out/result.json")).unwrap();
    let ares_report = fs::read(ares_cwd.join("out/result.json")).unwrap();
    assert_eq!(
        result_comparison_bytes(&ares_report),
        result_comparison_bytes(&native_report),
        "complete report differs at {root:?}"
    );
    assert_eq!(
        normalized_gcode(&ares_cwd.join("out/plate_1.gcode")),
        normalized_gcode(&native_cwd.join("out/plate_1.gcode")),
        "normalized G-code differs at {root:?}"
    );
}

#[test]
fn drc_sequential_and_edgebreaker_cubes_match_native() {
    for filename in ["cube_edgebreaker.drc", "cube_sequential.drc"] {
        let case = filename.trim_end_matches(".drc");
        let (runner, root, settings, filaments) = case_root(case);
        copy_fixture(&root, filename);
        let argv = slice_argv(&root, (&settings, &filaments), filename);
        assert_slice_matches(&runner, &root, &argv);
    }
}

#[test]
fn drc_invalid_file_matches_native_error() {
    let (runner, root, settings, filaments) = case_root("invalid");
    let filename = "invalid.drc";
    fs::write(root.join(filename), b"not a draco file").unwrap();
    let argv = slice_argv(&root, (&settings, &filaments), filename);
    let native = run(runner.bin(), &root, "native", &argv);
    let native_cwd = root.join("native/cwd");
    assert_eq!(native.status.code(), Some(250), "Native exit at {root:?}");
    let ares = run(Path::new(env!("CARGO_BIN_EXE_ares")), &root, "ares", &argv);
    let ares_cwd = root.join("ares/cwd");
    assert_eq!(ares.status.code(), native.status.code(), "{root:?}");
    assert_eq!(ares.stdout, native.stdout, "stdout differs at {root:?}");
    assert_eq!(ares.stderr, native.stderr, "stderr differs at {root:?}");
    assert_eq!(inventory(&ares_cwd), inventory(&native_cwd), "{root:?}");
    let native_report = fs::read(native_cwd.join("out/result.json")).unwrap();
    let ares_report = fs::read(ares_cwd.join("out/result.json")).unwrap();
    assert_eq!(
        result_comparison_bytes(&ares_report),
        result_comparison_bytes(&native_report),
        "complete report differs at {root:?}"
    );
}
