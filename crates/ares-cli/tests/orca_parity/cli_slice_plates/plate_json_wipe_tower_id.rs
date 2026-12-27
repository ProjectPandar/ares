use std::{
    ffi::OsString,
    fs,
    io::{Cursor, Read, Write},
    path::Path,
};

use serde_json::{Value, json};

use super::super::cli_no_check::run;
use super::PROJECT;
use crate::{artifacts, runner::OrcaRunner};

fn two_plate_smooth_tower_project() -> Vec<u8> {
    let mut input = zip::ZipArchive::new(Cursor::new(PROJECT)).unwrap();
    let mut output = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for index in 0..input.len() {
        let mut entry = input.by_index(index).unwrap();
        let mut bytes = Vec::new();
        entry.read_to_end(&mut bytes).unwrap();
        let name = entry.name().to_owned();
        if name == "Metadata/project_settings.config" {
            let mut settings: Value = serde_json::from_slice(&bytes).unwrap();
            settings["timelapse_type"] = json!("1");
            bytes = serde_json::to_vec(&settings).unwrap();
        }
        output
            .start_file(name, zip::write::SimpleFileOptions::DEFAULT)
            .unwrap();
        output.write_all(&bytes).unwrap();
    }
    output.finish().unwrap().into_inner()
}

fn read_plate_json(archive_path: &Path, member: &str) -> Value {
    let bytes = fs::read(archive_path).unwrap();
    let mut archive = zip::ZipArchive::new(Cursor::new(bytes)).unwrap();
    let mut entry = archive.by_name(member).unwrap();
    let mut json_bytes = Vec::new();
    entry.read_to_end(&mut json_bytes).unwrap();
    serde_json::from_slice(&json_bytes).unwrap()
}

fn verify(label: &str, flags: &[&str], expected_tower_id: u64) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = tempfile::Builder::new()
        .prefix(&format!("plate-json-tower-id-{label}-"))
        .tempdir_in(artifacts::root_from_env().unwrap())
        .unwrap()
        .keep();
    let input = root.join("two-plates-tower.3mf");
    fs::write(&input, two_plate_smooth_tower_project()).unwrap();
    let mut argv: Vec<OsString> = flags.iter().map(OsString::from).collect();
    argv.extend([
        "--export-3mf".into(),
        "out.3mf".into(),
        "--outputdir".into(),
        "out".into(),
        input.into_os_string(),
    ]);
    let native = run(runner.bin(), &root, "native", &argv);
    assert_eq!(native.status.code(), Some(0), "{root:?}");
    let ares = run(Path::new(env!("CARGO_BIN_EXE_ares")), &root, "ares", &argv);
    assert_eq!(ares.status.code(), Some(0), "{root:?}");

    let native_plate = read_plate_json(
        &root.join("native/cwd/out/out.3mf"),
        "Metadata/plate_2.json",
    );
    let ares_plate = read_plate_json(&root.join("ares/cwd/out/out.3mf"), "Metadata/plate_2.json");
    let native_tower = native_plate["bbox_objects"]
        .as_array()
        .unwrap()
        .iter()
        .find(|obj| obj["name"] == "wipe_tower")
        .expect("native plate_2.json wipe_tower");
    let ares_tower = ares_plate["bbox_objects"]
        .as_array()
        .unwrap()
        .iter()
        .find(|obj| obj["name"] == "wipe_tower")
        .expect("ares plate_2.json wipe_tower");
    assert_eq!(
        native_tower["id"].as_u64(),
        Some(expected_tower_id),
        "native wipe_tower id: {root:?}"
    );
    assert_eq!(
        ares_tower["id"], native_tower["id"],
        "ares wipe_tower id mismatch: {root:?}"
    );
    assert_eq!(
        ares_tower["bbox"], native_tower["bbox"],
        "ares wipe_tower bbox mismatch: {root:?}"
    );
    assert_eq!(
        ares_plate["bbox_all"], native_plate["bbox_all"],
        "ares bbox_all mismatch: {root:?}"
    );
}

#[test]
fn unarranged_slice_all_uses_initial_curr_plate_for_wipe_tower_id() {
    verify("slice-0", &["--slice", "0"], 1000);
}

#[test]
fn unarranged_selected_plate_uses_initial_curr_plate_for_wipe_tower_id() {
    verify("slice-2", &["--slice", "2"], 1000);
}

#[test]
fn arranged_selected_plate_uses_selected_plate_index_for_wipe_tower_id() {
    verify("arrange-slice-2", &["--arrange", "1", "--slice", "2"], 1001);
}
