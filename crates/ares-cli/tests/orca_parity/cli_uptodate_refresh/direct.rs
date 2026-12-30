use crate::runner::native_command::Command;
use std::process::Output;
use std::{fs, path::Path};

use crate::runner::OrcaRunner;

use super::{artifact_dir, banner_normalized, project};

#[path = "direct/bed_recenter.rs"]
mod bed_recenter;
#[path = "direct/belt_shrink.rs"]
mod belt_shrink;
#[path = "direct/larger_bed.rs"]
mod larger_bed;
#[path = "direct/larger_bed_multiplate.rs"]
mod larger_bed_multiplate;
#[path = "direct/prime_tower_shrink.rs"]
mod prime_tower_shrink;

const REFRESH_ARGS: &[&str] = &[
    "--uptodate",
    "--uptodate-settings",
    "machine.json;process.json",
    "--uptodate-filaments",
    "filament.json",
];

#[test]
fn direct_slice_refreshes_selected_plate_from_flat_files() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = &artifact_dir();
    let (native_root, ares_root) = fixture(root);
    let argv = direct_args(1, "out", REFRESH_ARGS);
    let (native, ares) = run_pair(&runner, &native_root, &ares_root, &argv);
    assert_pair_succeeded(&native, &ares, root);
    assert_gcode_equal(&native_root, &ares_root);
}

#[test]
fn direct_slice_all_plates_forwards_skip_modified_gcodes() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = &artifact_dir();
    let (native_root, ares_root) = fixture(root);
    for (output, skip) in [
        ("out-skip", "--skip-modified-gcodes"),
        ("out-keep", "--skip-modified-gcodes=false"),
    ] {
        let args = [["--uptodate", skip].as_slice(), &REFRESH_ARGS[1..]].concat();
        let argv = direct_args(0, output, &args);
        let (native, ares) = run_pair(&runner, &native_root, &ares_root, &argv);
        assert_pair_succeeded(&native, &ares, root);
        assert_gcode_equal_at(&native_root, &ares_root, output);
    }
}

#[test]
fn direct_slice_ignores_inactive_lists_and_matches_count_errors() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = &artifact_dir();
    let (native_root, ares_root) = fixture(root);
    let inactive = direct_args(
        1,
        "out-inactive",
        &[
            "--uptodate-settings",
            "missing-settings.json",
            "--uptodate-filaments",
            "missing-filaments.json",
        ],
    );
    let (native, ares) = run_pair(&runner, &native_root, &ares_root, &inactive);
    assert_pair_succeeded(&native, &ares, root);
    assert_gcode_equal_at(&native_root, &ares_root, "out-inactive");

    let wrong_count = direct_args(
        1,
        "out-wrong-count",
        &[
            "--uptodate",
            "--uptodate-settings",
            "machine.json;process.json",
            "--uptodate-filaments",
            "filament.json;filament.json",
        ],
    );
    let (native, ares) = run_pair(&runner, &native_root, &ares_root, &wrong_count);
    assert_eq!(native.status.code(), Some(254), "Native: {root:?}");
    assert_eq!(ares.status.code(), Some(254), "Ares: {root:?}");
    assert!(!native_root.join("out-wrong-count/plate_1.gcode").exists());
    assert!(!ares_root.join("out-wrong-count/plate_1.gcode").exists());
}

fn fixture(root: &Path) -> (std::path::PathBuf, std::path::PathBuf) {
    project(root);
    let native_root = root.join("native");
    let ares_root = root.join("ares");
    for directory in [&native_root, &ares_root] {
        fs::create_dir(directory).unwrap();
        for file in [
            "retained.3mf",
            "machine.json",
            "process.json",
            "filament.json",
        ] {
            fs::copy(root.join(file), directory.join(file)).unwrap();
        }
    }
    (native_root, ares_root)
}

fn direct_args<'a>(selection: i32, output: &'a str, extra: &[&'a str]) -> Vec<&'a str> {
    [
        [
            "--slice",
            if selection == 0 { "0" } else { "1" },
            "--arrange",
            "0",
            "--outputdir",
            output,
        ]
        .as_slice(),
        extra,
        &["retained.3mf"],
    ]
    .concat()
}

fn run_pair(
    runner: &OrcaRunner,
    native_root: &Path,
    ares_root: &Path,
    argv: &[&str],
) -> (Output, Output) {
    let output = argv
        .windows(2)
        .find_map(|pair| (pair[0] == "--outputdir").then_some(pair[1]))
        .unwrap();
    fs::create_dir_all(native_root.join(output)).unwrap();
    fs::create_dir_all(ares_root.join(output)).unwrap();
    let native = Command::new(runner.bin())
        .current_dir(native_root)
        .args(argv)
        .output()
        .unwrap();
    let ares = Command::new(env!("CARGO_BIN_EXE_ares"))
        .current_dir(ares_root)
        .args(argv)
        .output()
        .unwrap();
    (native, ares)
}

fn assert_pair_succeeded(native: &Output, ares: &Output, root: &Path) {
    assert!(
        native.status.success(),
        "Native direct refresh: {}; {root:?}",
        String::from_utf8_lossy(&native.stderr)
    );
    assert!(
        ares.status.success(),
        "Ares direct refresh: {}; {root:?}",
        String::from_utf8_lossy(&ares.stderr)
    );
}

fn assert_gcode_equal(native_root: &Path, ares_root: &Path) {
    assert_gcode_equal_at(native_root, ares_root, "out");
}

fn assert_gcode_equal_at(native_root: &Path, ares_root: &Path, output: &str) {
    let expected = fs::read(native_root.join(output).join("plate_1.gcode")).unwrap();
    let actual = fs::read(ares_root.join(output).join("plate_1.gcode")).unwrap();
    assert_eq!(banner_normalized(&expected), banner_normalized(&actual));
}
