//! `--min_save` is read independently of `--export-3mf`
//! (`OrcaSlicer.cpp:1589-1591`) and consumed only by the sliced 3MF publisher
//! (`OrcaSlicer.cpp:8402-8403`): a saved-project slice without `--export-3mf`
//! still slices, writes G-code and the success report.
#![cfg(target_os = "linux")]

use crate::runner::native_command::Command;
use std::{
    fs,
    path::{Path, PathBuf},
};

use crate::{cli_retained_input::normalize_generator, native_wall_clock::result_comparison_bytes};

const INPUT: &str = "tests/parity/validation/allow-mix-temp/compatible.3mf";

fn input() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join(INPUT)
}

fn case_root(case: &str) -> PathBuf {
    let prefix = format!("cli-min-save-{case}-");
    let mut builder = tempfile::Builder::new();
    builder.prefix(&prefix);
    let root = match std::env::var_os("ARES_PARITY_ARTIFACT_ROOT") {
        Some(root) => builder.tempdir_in(root),
        None => builder.tempdir(),
    }
    .unwrap()
    .keep();
    for side in ["native", "ares"] {
        fs::create_dir(root.join(side)).unwrap();
    }
    root
}

fn run(bin: &Path, dir: &Path, args: &[&str]) -> std::process::Output {
    Command::new(bin)
        .current_dir(dir)
        .args(args)
        .arg(input())
        .output()
        .unwrap()
}

#[test]
fn min_save_without_export_3mf_slices_like_native() {
    let Some(runner) = crate::runner::OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = case_root("saved-slice");
    let args = ["--slice", "1", "--outputdir", "out", "--min-save"];
    let native = run(runner.bin(), &root.join("native"), &args);
    let ares = run(
        Path::new(env!("CARGO_BIN_EXE_ares")),
        &root.join("ares"),
        &args,
    );

    assert_eq!(native.status.code(), Some(0), "{root:?}");
    assert_eq!(ares.status.code(), native.status.code(), "{root:?}");
    assert_eq!(ares.stdout, native.stdout, "{root:?}");
    assert_eq!(ares.stderr, native.stderr, "{root:?}");

    for side in ["native", "ares"] {
        let dir = root.join(side);
        assert!(dir.join("00000.log").is_file(), "{root:?}");
        assert!(dir.join("out/plate_1.gcode").is_file(), "{root:?}");
        assert!(dir.join("out/result.json").is_file(), "{root:?}");
    }

    let gcode = |side: &str, producer: &str| {
        normalize_generator(
            &fs::read_to_string(root.join(side).join("out/plate_1.gcode")).unwrap(),
            producer,
        )
    };
    assert_eq!(
        gcode("ares", "Ares"),
        gcode("native", "OrcaSlicer"),
        "G-code differs: {root:?}"
    );
    let result = |side: &str| {
        result_comparison_bytes(&fs::read(root.join(side).join("out/result.json")).unwrap())
    };
    assert_eq!(result("ares"), result("native"), "{root:?}");
}
