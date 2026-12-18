#![cfg(target_os = "linux")]

use std::{
    ffi::OsString,
    fs,
    io::{Cursor, Write},
    path::Path,
};

use super::{
    cli_no_check::run,
    direct_stl_slice::{inventory, normalized_gcode},
};
use crate::OrcaRunner;

const ARES: &str = env!("CARGO_BIN_EXE_ares");
const SETTINGS: &str = "Metadata/project_settings.config";
const BRIDGE_PROJECT: &[u8] =
    include_bytes!("../../../../tests/parity/internal-bridge-output/triangles-count1.3mf");

#[test]
fn nil_internal_bridge_speed_is_a_slice_failure() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = runner.work_dir();
    let argv = bridge_arguments(root, "nil");
    assert_failure(root, &argv);
}

#[test]
fn finite_internal_bridge_speed_matches_native_complete_gcode() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = runner.work_dir();
    let argv = bridge_arguments(root, "25%");
    let slice = |bin: &Path, engine| {
        let output = run(bin, root, engine, &argv);
        assert!(
            output.status.success(),
            "{engine} at {root:?}: {}",
            String::from_utf8_lossy(&output.stderr)
        );
        normalized_gcode(&root.join(engine).join("cwd/out/plate_1.gcode"))
    };
    let native = slice(runner.bin(), "native");
    assert!(
        native
            .split(|&byte| byte == b'\n')
            .any(|line| line == b";TYPE:Internal Bridge"),
        "{root:?}"
    );
    let ares = slice(Path::new(ARES), "ares");
    assert!(
        ares == native,
        "complete ordered G-code differs at {root:?}"
    );
}

pub(super) fn assert_failure(root: &Path, argv: &[OsString]) {
    let output = run(Path::new(ARES), root, "ares", argv);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!(
        output.status.code(),
        Some(156),
        "Ares at {root:?}: {stderr}"
    );
    assert_eq!(
        stderr, "non-finite feedrate cannot be emitted\n",
        "{root:?}"
    );
    let out = root.join("ares/cwd/out");
    assert_eq!(inventory(&out), ["result.json"], "{root:?}");
    let report: serde_json::Value =
        serde_json::from_slice(&fs::read(out.join("result.json")).unwrap()).unwrap();
    assert_eq!(report["return_code"], -100, "{root:?}");
    assert_eq!(
        report["error_string"], "non-finite feedrate cannot be emitted",
        "{root:?}"
    );
}

fn bridge_arguments(root: &Path, speed: &str) -> Vec<OsString> {
    let mut archive = zip::ZipArchive::new(Cursor::new(BRIDGE_PROJECT)).unwrap();
    let mut settings: serde_json::Value =
        serde_json::from_reader(archive.by_name(SETTINGS).unwrap()).unwrap();
    assert_eq!(
        settings["internal_bridge_speed"],
        serde_json::json!(["150%"])
    );
    settings["internal_bridge_speed"] = serde_json::json!([speed]);
    // Supply Native's implicit footer defaults explicitly in both inputs.
    settings["compatible_process_expression_group"] = serde_json::json!([""]);
    settings["pellet_flow_coefficient"] = serde_json::json!(["0.4157"]);
    let input = root.join("bridge.3mf");
    let mut project = zip::ZipWriter::new(fs::File::create(&input).unwrap());
    for index in 0..archive.len() {
        let entry = archive.by_index(index).unwrap();
        if entry.name() == SETTINGS {
            project
                .start_file(SETTINGS, zip::write::SimpleFileOptions::default())
                .unwrap();
            project
                .write_all(&serde_json::to_vec(&settings).unwrap())
                .unwrap();
        } else {
            project.raw_copy_file(entry).unwrap();
        }
    }
    project.finish().unwrap();
    ["--debug", "0", "--slice", "0", "--outputdir", "out"]
        .into_iter()
        .map(OsString::from)
        .chain([input.into_os_string()])
        .collect()
}

const X1C_STOCK: &[u8] = include_bytes!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../tests/parity/adaptive-cubic-bodies/x1c-stock.3mf"
));
const X1C_STOCK_SHA256: &str = "8c7a15c59f621035d65d6b513df0248c7ea669f5bb5aa524a7ddda7a4df15fe2";

#[test]
fn zero_internal_bridge_speed_matches_native_complete_gcode() {
    compare_zero_internal_bridge_speed("zero", "0");
}

#[test]
fn zero_percent_internal_bridge_speed_matches_native_complete_gcode() {
    compare_zero_internal_bridge_speed("zero-percent", "0%");
}

fn compare_zero_internal_bridge_speed(label: &str, value: &str) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    assert_eq!(
        crate::runner::native_api_cli::sha(X1C_STOCK),
        X1C_STOCK_SHA256
    );
    let options = ["--internal-bridge-speed", value];
    let case = crate::runner::native_api_cli::NativeCase::slice_live_with_args(
        &runner,
        X1C_STOCK,
        &format!("internal-bridge-speed-{label}-"),
        &options,
    );
    let output_dir = case.root.join("ares-out");
    fs::create_dir(&output_dir).unwrap();
    let cli = std::process::Command::new(ARES)
        .arg("--slice")
        .arg("1")
        .arg("--outputdir")
        .arg(&output_dir)
        .args(options)
        .arg(case.root.join("input.3mf"))
        .output()
        .unwrap();
    fs::write(case.root.join("ares.cli.stdout"), &cli.stdout).unwrap();
    fs::write(case.root.join("ares.cli.stderr"), &cli.stderr).unwrap();
    assert!(cli.status.success(), "Ares {label}: {cli:?}");
    let ares = fs::read(output_dir.join("plate_1.gcode")).unwrap();
    crate::golden::compare_ordered_bytes_generator_only(case.native.as_bytes(), &ares)
        .unwrap_or_else(|error| panic!("{label}: {error}; {:?}", case.root));
}
