//! Object metadata overrides of per-variant keys take the process
//! variant slot (`set_variant_override` / `set_to_index`,
//! PrintObject.cpp:4289-4295; PrintConfig.cpp:11392-11401,12391-12413;
//! PrintApply.cpp:1424-1429), not the source column the mapped
//! extruder index names. Spec:
//! docs/architecture/object-variant-override-order.md.

use std::{fs, io};

use sha2::{Digest, Sha256};

use crate::load_settings_cli::{banner_normalized, stages_run};
use crate::runner::stages::{self, Stage};

const INPUT: &[u8] = include_bytes!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../tests/parity/remaining-filament-variants/distinct.3mf"
));
const INPUT_SHA256: &str = "6160c4189456184da68af273937e448f210a06719ade2059cb92f4e7da133aeb";

#[test]
fn object_default_jerk_list2_matches_native() {
    run_case("default_jerk", "3,7", false, "M205 X7 Y7");
}

#[test]
fn object_default_jerk_single_matches_native() {
    run_case("default_jerk", "7", false, "M205 X7 Y7");
}

#[test]
fn object_default_jerk_nil_column_matches_native() {
    run_case("default_jerk", "nil,7", false, "M205 X7 Y7");
}

#[test]
fn object_default_jerk_value_then_nil_matches_native() {
    run_case("default_jerk", "3,nil", false, "M205 X8.00 Y8.00");
}

#[test]
fn object_outer_acceleration_list2_matches_native() {
    run_case("outer_wall_acceleration", "311,411", true, "M204 S411");
}

#[test]
fn object_outer_acceleration_single_matches_native() {
    run_case("outer_wall_acceleration", "411", true, "M204 S411");
}

/// `project_default_acceleration` opens the per-role acceleration
/// branch (a zero default disables every per-print acceleration
/// switch), which the stock fixture value `0` would otherwise mask.
fn run_case(
    key: &str,
    object_value: &str,
    project_default_acceleration: bool,
    expected_native_line: &str,
) {
    let Some(runner) = crate::runner::OrcaRunner::from_env().unwrap() else {
        return;
    };
    let directory = tempfile::Builder::new()
        .prefix("object-variant-override-")
        .tempdir()
        .unwrap()
        .keep();
    let digest = Sha256::digest(INPUT)
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect::<String>();
    assert_eq!(digest, INPUT_SHA256, "frozen resave source distinct.3mf");
    fs::write(directory.join("input.3mf"), INPUT).unwrap();

    // Native re-saves the tracked input, so both binaries slice the
    // Native-current embedded project.
    stages::run(
        runner.bin(),
        [
            "--debug",
            "0",
            "--export-3mf",
            "saved.3mf",
            "--arrange",
            "0",
            "input.3mf",
        ]
        .map(str::to_owned),
        Stage::Export,
        &directory,
    )
    .unwrap();

    // One object metadata entry, as the GUI object settings write it,
    // then a Native re-save so the sliced bytes are Native-written.
    let saved = fs::read(directory.join("saved.3mf")).unwrap();
    let edited = edit_project(&saved, key, object_value, project_default_acceleration);
    fs::write(directory.join("edited.3mf"), edited).unwrap();
    stages::run(
        runner.bin(),
        [
            "--debug",
            "0",
            "--export-3mf",
            "case.3mf",
            "--arrange",
            "0",
            "edited.3mf",
        ]
        .map(str::to_owned),
        Stage::Export,
        &directory,
    )
    .unwrap();

    let mut native_argv: Vec<&str> = vec![
        "--debug",
        "0",
        "--slice",
        "0",
        "--arrange",
        "0",
        "--outputdir",
        "native-output",
    ];
    native_argv.push("case.3mf");
    stages_run(&runner, &directory, &native_argv);
    let native = fs::read(directory.join("native-output/plate_1.gcode")).unwrap();
    assert!(
        native
            .split(|byte| *byte == b'\n')
            .any(|line| line.starts_with(expected_native_line.as_bytes())),
        "Native did not emit {expected_native_line:?}; artifacts {}",
        directory.display(),
    );

    let ares_argv: Vec<&str> = vec![
        "--slice",
        "0",
        "--arrange",
        "0",
        "--outputdir",
        "ares-output",
        "case.3mf",
    ];
    let output = std::process::Command::new(env!("CARGO_BIN_EXE_ares"))
        .current_dir(&directory)
        .args(&ares_argv)
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "ares rejected the object variant argv:\n{}",
        String::from_utf8_lossy(&output.stderr),
    );
    let ares = fs::read(directory.join("ares-output/plate_1.gcode")).unwrap();
    assert_eq!(
        banner_normalized(&native),
        banner_normalized(&ares),
        "object {key}={object_value} whole-file divergence; artifacts {}",
        directory.display(),
    );
}

fn edit_project(
    saved: &[u8],
    key: &str,
    object_value: &str,
    project_default_acceleration: bool,
) -> Vec<u8> {
    let mut archive = zip::ZipArchive::new(io::Cursor::new(saved)).unwrap();
    let mut writer = zip::ZipWriter::new(io::Cursor::new(Vec::new()));
    for index in 0..archive.len() {
        let mut entry = archive.by_index(index).unwrap();
        let name = entry.name().to_owned();
        let options = zip::write::SimpleFileOptions::default();
        if name == "Metadata/model_settings.config" {
            let mut bytes = Vec::new();
            io::copy(&mut entry, &mut bytes).unwrap();
            let xml = String::from_utf8(bytes).unwrap();
            let updated = insert_object_metadata(&xml, key, object_value);
            writer.start_file(&name, options).unwrap();
            io::Write::write_all(&mut writer, updated.as_bytes()).unwrap();
        } else if name == "Metadata/project_settings.config" && project_default_acceleration {
            let mut bytes = Vec::new();
            io::copy(&mut entry, &mut bytes).unwrap();
            let mut settings: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
            settings["default_acceleration"] = serde_json::json!(["300"]);
            writer.start_file(&name, options).unwrap();
            io::Write::write_all(
                &mut writer,
                serde_json::to_vec(&settings).unwrap().as_slice(),
            )
            .unwrap();
        } else {
            writer.raw_copy_file(entry).unwrap();
        }
    }
    writer.finish().unwrap().into_inner()
}

/// Insert one metadata entry as the first child of the first object,
/// matching the position the project writer emits object settings in.
fn insert_object_metadata(xml: &str, key: &str, value: &str) -> String {
    let start = xml.find("<object").expect("model settings hold an object");
    let open_end = xml[start..].find('>').expect("object opening tag closes") + start + 1;
    let entry = format!("\n    <metadata key=\"{key}\" value=\"{value}\"/>");
    let mut updated = String::with_capacity(xml.len() + entry.len());
    updated.push_str(&xml[..open_end]);
    updated.push_str(&entry);
    updated.push_str(&xml[open_end..]);
    updated
}
