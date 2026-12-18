//! H2D rebuild + CLI `--flush-multiplier` override parity rows.
#![cfg(target_os = "linux")]

use std::{
    fs,
    path::{Path, PathBuf},
};

use crate::{
    case_support::{cli_inventory, invoke_cli},
    golden::compare_ordered_bytes_generator_only,
    native_wall_clock::result_comparison_bytes,
    runner::OrcaRunner,
};

const H2D_MISSING_MATRIX: &[u8] = include_bytes!(
    "../../../../tests/parity/flush-multiplier-cli-override/h2d-single-pla-missing-matrix.3mf"
);

fn artifact_dir() -> PathBuf {
    tempfile::Builder::new()
        .prefix("flush-multiplier-cli-override-")
        .tempdir_in(crate::artifacts::root_from_env().unwrap())
        .unwrap()
        .keep()
}

fn compare_row(label: &str, flags: &[&str]) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = artifact_dir();
    let mut argv = vec!["--slice", "1", "--outputdir", "out"];
    argv.extend_from_slice(flags);
    argv.push("input.3mf");
    let mut codes = [None, None];
    for (index, (engine, bin)) in [
        ("native", runner.bin().as_path()),
        ("ares", Path::new(env!("CARGO_BIN_EXE_ares"))),
    ]
    .into_iter()
    .enumerate()
    {
        let cwd = root.join(engine).join("cwd");
        fs::create_dir_all(&cwd).unwrap();
        fs::write(cwd.join("input.3mf"), H2D_MISSING_MATRIX).unwrap();
        codes[index] = invoke_cli(bin, &cwd, &argv);
    }
    let native = root.join("native");
    let ares = root.join("ares");
    let native_cwd = native.join("cwd");
    let ares_cwd = ares.join("cwd");
    let context = format!("{label}; {root:?}");
    assert_eq!(codes[1], codes[0], "exit code mismatch: {context}");
    for channel in ["stdout.log", "stderr.log"] {
        assert_eq!(
            fs::read(ares.join(channel)).unwrap(),
            fs::read(native.join(channel)).unwrap(),
            "{channel} mismatch: {context}"
        );
    }
    assert_eq!(
        cli_inventory(&ares_cwd),
        cli_inventory(&native_cwd),
        "inventory mismatch: {context}"
    );
    assert_eq!(
        fs::read(ares_cwd.join("00000.log")).ok(),
        fs::read(native_cwd.join("00000.log")).ok(),
        "00000.log mismatch: {context}"
    );
    let native_report = fs::read(native_cwd.join("out/result.json")).ok();
    let ares_report = fs::read(ares_cwd.join("out/result.json")).ok();
    match (native_report, ares_report) {
        (Some(native_report), Some(ares_report)) => assert_eq!(
            result_comparison_bytes(&ares_report),
            result_comparison_bytes(&native_report),
            "result.json mismatch: {context}"
        ),
        (None, None) => {}
        _ => panic!("result.json presence mismatch: {context}"),
    }
    let native_gcode = fs::read(native_cwd.join("out/plate_1.gcode")).ok();
    let ares_gcode = fs::read(ares_cwd.join("out/plate_1.gcode")).ok();
    match (native_gcode, ares_gcode) {
        (Some(native_gcode), Some(ares_gcode)) => {
            compare_ordered_bytes_generator_only(&native_gcode, &ares_gcode)
                .unwrap_or_else(|error| panic!("gcode mismatch: {context}: {error}"));
        }
        (None, None) => {}
        _ => panic!("gcode presence mismatch: {context}"),
    }
}

#[test]
fn flush_multiplier_cli_scalar_override_matches_native() {
    compare_row("scalar-override", &["--flush-multiplier", "0.45"]);
}

#[test]
fn flush_multiplier_rebuild_without_override_matches_native() {
    compare_row("saved-multiplier", &[]);
}

#[test]
fn flush_multiplier_cli_vector_override_matches_native() {
    compare_row("vector-override", &["--flush-multiplier", "0.45,0.6"]);
}
