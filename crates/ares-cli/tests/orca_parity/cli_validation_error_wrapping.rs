#![cfg(target_os = "linux")]

use std::{
    ffi::OsString,
    fs,
    io::{Cursor, Read, Write},
    path::Path,
};

use serde_json::{Value, json};

use super::cli_no_check::{inventory, run};
use crate::{
    artifacts, native_environment, native_wall_clock::result_comparison_bytes, runner::OrcaRunner,
};

const CROSSING: &[u8] =
    include_bytes!("../../../../tests/parity/mesh-edge-pairing/crossing-gaps.3mf");
const TOOLPATH: &[u8] = include_bytes!(
    "../../../../.generated-fixtures/tests/parity/validation/timelapse-unprintable-gcode.3mf"
);

#[test]
fn export_path_conflict_keeps_native_failure() {
    compare(Case {
        label: "path-conflict",
        name: "crossing-gaps.3mf",
        input: CROSSING,
        actions: &["--slice", "1", "--export-3mf", "out.3mf"],
        native_exit: 155,
        native_return_code: -101,
        expected_log: None,
    });
}

#[test]
fn export_toolpath_outside_with_adaptive_pa_warning_keeps_native_failure() {
    let input = toolpath_outside_with_adaptive_pa_warning();
    compare(Case {
        label: "toolpath-adaptive-pa",
        name: "input.3mf",
        input: &input,
        actions: &["--slice", "1", "--export-3mf", "out.3mf"],
        native_exit: 154,
        native_return_code: -102,
        expected_log: Some("Adaptive pressure advance is enabled"),
    });
}

struct Case<'a> {
    label: &'a str,
    name: &'a str,
    input: &'a [u8],
    actions: &'a [&'a str],
    native_exit: i32,
    native_return_code: i32,
    expected_log: Option<&'a str>,
}

fn compare(case: Case<'_>) {
    let Case {
        label,
        name,
        input,
        actions,
        native_exit,
        native_return_code,
        expected_log,
    } = case;
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        native_environment::skipped("CLI validation warning error Native unavailable");
        return;
    };
    let root = tempfile::Builder::new()
        .prefix(&format!("cli-validation-error-{label}-"))
        .tempdir_in(artifacts::root_from_env().unwrap())
        .unwrap()
        .keep();
    let project = root.join(name);
    fs::write(&project, input).unwrap();
    let mut argv: Vec<OsString> = ["--debug", "2", "--outputdir", "out"]
        .into_iter()
        .chain(actions.iter().copied())
        .map(OsString::from)
        .collect();
    argv.push(project.into());
    fs::write(root.join("argv.json"), serde_json::to_vec(&argv).unwrap()).unwrap();

    let native = run(runner.bin(), &root, "native", &argv);
    let ares = run(Path::new(env!("CARGO_BIN_EXE_ares")), &root, "ares", &argv);
    let native_cwd = root.join("native/cwd");
    let ares_cwd = root.join("ares/cwd");
    let native_report = fs::read(native_cwd.join("out/result.json")).unwrap();
    let report: Value = serde_json::from_slice(&native_report).unwrap();
    assert_eq!(
        native.status.code(),
        Some(native_exit),
        "{label}: Native exit: {root:?}"
    );
    assert_eq!(
        report["return_code"], native_return_code,
        "{label}: {root:?}"
    );
    assert_eq!(
        ares.status.code(),
        native.status.code(),
        "{label}: exit code: {root:?}"
    );
    assert_eq!(ares.stderr, native.stderr, "{label}: stderr: {root:?}");
    assert_eq!(ares.stdout, native.stdout, "{label}: stdout: {root:?}");
    assert_eq!(
        inventory(&ares_cwd),
        inventory(&native_cwd),
        "{label}: inventory: {root:?}"
    );
    let ares_report = fs::read(ares_cwd.join("out/result.json")).unwrap();
    assert!(
        result_comparison_bytes(&ares_report) == result_comparison_bytes(&native_report),
        "{label}: complete report differs: {root:?}"
    );
    if let Some(expected) = expected_log {
        for side in ["native", "ares"] {
            let log = fs::read_to_string(root.join(side).join("cwd/00000.log")).unwrap();
            assert!(log.contains(expected), "{label}: {side} log: {root:?}");
        }
    }
}

fn toolpath_outside_with_adaptive_pa_warning() -> Vec<u8> {
    let mut input = zip::ZipArchive::new(Cursor::new(TOOLPATH)).unwrap();
    let mut output = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for index in 0..input.len() {
        let mut file = input.by_index(index).unwrap();
        let mut bytes = Vec::new();
        file.read_to_end(&mut bytes).unwrap();
        if file.name() == "Metadata/project_settings.config" {
            let mut settings: Value = serde_json::from_slice(&bytes).unwrap();
            settings["printable_area"] = json!(["0x0", "150x0", "150x150", "0x150"]);
            settings["enable_prime_tower"] = json!("0");
            settings["timelapse_type"] = json!("0");
            settings["skirt_distance"] = json!("40");
            settings["adaptive_pressure_advance"] = json!(["1"]);
            settings["adaptive_pressure_advance_model"] = json!(["0,0,0\n0,0,0"]);
            settings["enable_pressure_advance"] = json!(["1"]);
            bytes = serde_json::to_vec(&settings).unwrap();
        }
        output
            .start_file(
                file.name(),
                zip::write::SimpleFileOptions::default().compression_method(file.compression()),
            )
            .unwrap();
        output.write_all(&bytes).unwrap();
    }
    output.finish().unwrap().into_inner()
}
