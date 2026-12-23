use std::{
    fs,
    io::{Cursor, Read, Write},
    path::Path,
};

use ares_core::{ConfigOverrides, PlaterSession};
use serde_json::{Value, json};
use zip::{ZipArchive, ZipWriter, write::SimpleFileOptions};

use crate::{
    OrcaRunner,
    runner::{native_api_cli::NativeCase, stages},
};

const CROSS_HEAD: &[u8] =
    include_bytes!("../../../../tests/parity/type1-nozzle-change-markers/cross-head.3mf");
const CUBE: &[u8] = include_bytes!("../../../../tests/parity/cube10.stl");
const MODEL_SETTINGS: &str = "Metadata/model_settings.config";
const AUTO_MODE: &str = "    <metadata key=\"filament_map_mode\" value=\"Auto For Flush\"/>";

#[path = "plate_filament_map_mode/migration.rs"]
mod migration;

#[test]
fn slices_a_saved_plate_without_a_mode_as_auto_for_flush() {
    compare_slice(
        None,
        ["Auto For Flush", "2,1", "1,0"],
        &["; NOZZLE_CHANGE_START OF0 NF1 ON1 NN0"],
    );
}

#[test]
fn slices_a_saved_plate_with_a_same_nozzle_manual_map() {
    compare_slice(Some("1 1"), ["Manual", "1,1", "0,0"], &[]);
}

#[test]
fn slices_a_saved_plate_with_a_cross_nozzle_manual_map() {
    compare_slice(
        Some("1 2"),
        ["Manual", "1,2", "0,1"],
        &["; NOZZLE_CHANGE_START OF0 NF1 ON0 NN1"],
    );
}

#[test]
fn exports_the_default_mode_for_a_saved_plate_without_a_mode() {
    compare_reexport(None);
}

#[test]
fn reexports_an_explicit_manual_plate_mode_and_map() {
    compare_reexport(Some("1"));
}

fn compare_slice(map: Option<&str>, settings: [&str; 3], markers: &[&str]) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        crate::native_environment::skipped("plate filament mapping requires Native OrcaSlicer");
        return;
    };
    let input = rewrite(CROSS_HEAD, map, true);
    let native = NativeCase::slice(&runner, &input, "plate-map-mode-");
    assert_grouping(&native.native, settings, markers);
    fs::create_dir(native.root.join("out")).unwrap();
    let actual = std::process::Command::new(env!("CARGO_BIN_EXE_ares"))
        .current_dir(&native.root)
        .args(["--slice", "0", "--outputdir", "out", "input.3mf"])
        .output()
        .unwrap();
    fs::write(native.root.join("ares.stderr"), &actual.stderr).unwrap();
    assert!(actual.status.success(), "{:?}: {:?}", native.root, actual);
    let actual = fs::read_to_string(native.root.join("out/plate_1.gcode")).unwrap();
    crate::golden::compare_ordered_bytes_generator_only(
        native.native.as_bytes(),
        actual.as_bytes(),
    )
    .unwrap_or_else(|error| panic!("complete output: {error}; {:?}", native.root));
    assert_grouping(&actual, settings, markers);
}

fn assert_grouping(gcode: &str, settings: [&str; 3], markers: &[&str]) {
    for (key, value) in ["filament_map_mode", "filament_map", "filament_nozzle_map"]
        .into_iter()
        .zip(settings)
    {
        let prefix = format!("; {key} = ");
        let actual: Vec<_> = gcode
            .lines()
            .filter_map(|line| line.strip_prefix(&prefix))
            .collect();
        assert_eq!(actual, [value], "{key}");
    }
    let actual: Vec<_> = gcode
        .lines()
        .filter(|line| line.starts_with("; NOZZLE_CHANGE_START"))
        .collect();
    assert_eq!(actual, markers);
}

fn compare_reexport(map: Option<&str>) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        crate::native_environment::skipped("plate mode export requires Native OrcaSlicer");
        return;
    };
    let work = runner.work_dir();
    fs::write(work.join("input.stl"), CUBE).unwrap();
    let source = native_export(&runner, work, "input.stl", "initial.3mf");
    let input = rewrite(&source, map, false);
    fs::write(work.join("input.3mf"), &input).unwrap();
    let expected = native_export(&runner, work, "input.3mf", "native.3mf");
    let keys = ["filament_map_mode", "filament_maps"];
    let fields = plate_map_metadata(&expected, keys);
    let expected_mode = if map.is_some() {
        "Manual"
    } else {
        "Auto For Flush"
    };
    assert_eq!(
        fields,
        [
            vec![expected_mode.to_owned()],
            map.map(str::to_owned).into_iter().collect()
        ]
    );

    let session = PlaterSession::load(input).unwrap();
    let saved = session.save_project(&ConfigOverrides::default()).unwrap();
    fs::write(work.join("ares.3mf"), &saved).unwrap();
    assert_eq!(plate_map_metadata(&saved, keys), fields, "{work:?}");
}

fn native_export(runner: &OrcaRunner, work: &Path, input: &str, output: &str) -> Vec<u8> {
    stages::run(
        runner.bin(),
        ["--arrange", "0", "--export-3mf", output, input].map(str::to_owned),
        stages::Stage::Export,
        work,
    )
    .unwrap();
    fs::read(work.join(output)).unwrap()
}

fn plate_map_metadata<const N: usize>(input: &[u8], keys: [&str; N]) -> [Vec<String>; N] {
    let mut archive = ZipArchive::new(Cursor::new(input)).unwrap();
    let mut xml = String::new();
    archive
        .by_name(MODEL_SETTINGS)
        .unwrap()
        .read_to_string(&mut xml)
        .unwrap();
    assert_eq!(xml.matches("<plate>").count(), 1);
    let (plate, _) = xml
        .split_once("<plate>")
        .unwrap()
        .1
        .split_once("</plate>")
        .unwrap();
    keys.map(|key| {
        let prefix = format!("<metadata key=\"{key}\" value=\"");
        plate
            .lines()
            .filter_map(|line| line.trim_start().strip_prefix(&prefix))
            .map(|tail| tail.split_once('"').unwrap().0.to_owned())
            .collect()
    })
}

fn rewrite(input: &[u8], manual_map: Option<&str>, patch_motion: bool) -> Vec<u8> {
    let manual = manual_map.map_or_else(String::new, |map| format!(
        "    <metadata key=\"filament_map_mode\" value=\"Manual\"/>\n    <metadata key=\"filament_maps\" value=\"{map}\"/>\n"
    ));
    rewrite_with_plate_metadata(input, &manual, patch_motion)
}

fn rewrite_with_plate_metadata(input: &[u8], metadata: &str, patch_motion: bool) -> Vec<u8> {
    let mut archive = ZipArchive::new(Cursor::new(input)).unwrap();
    let mut writer = ZipWriter::new(Cursor::new(Vec::new()));
    for index in 0..archive.len() {
        let mut member = archive.by_index(index).unwrap();
        let mut bytes = Vec::new();
        member.read_to_end(&mut bytes).unwrap();
        if member.name() == MODEL_SETTINGS {
            let xml = String::from_utf8(bytes).unwrap();
            assert_eq!(xml.matches(AUTO_MODE).count(), 1);
            bytes = xml
                .replace(&format!("{AUTO_MODE}\n"), metadata)
                .into_bytes();
        } else if patch_motion && member.name() == "Metadata/project_settings.config" {
            let mut settings: Value = serde_json::from_slice(&bytes).unwrap();
            let gcode = settings["change_filament_gcode"]
                .as_str()
                .unwrap()
                .trim_end_matches('\n');
            // Native reads the tool-change position's X coordinate after this script.
            settings["change_filament_gcode"] = json!(format!("{gcode}\nG1 X80 Y265 F18000\n"));
            bytes = serde_json::to_vec(&settings).unwrap();
        }
        writer
            .start_file(member.name(), SimpleFileOptions::default())
            .unwrap();
        writer.write_all(&bytes).unwrap();
    }
    writer.finish().unwrap().into_inner()
}
