//! Region overrides of the non-nullable per-variant keys
//! (`print_extruder_id`, `print_extruder_variant`) take the variant
//! slot through the same type-blind arm as nullable keys
//! (`set_variant_override` / `set_to_index`,
//! PrintObject.cpp:4366-4375,4423; PrintConfig.cpp:11392-11401;
//! Config.hpp:612-632), at every region scope. Spec:
//! docs/architecture/region-variant-override-order.md.

use std::{fs, io};

use sha2::{Digest, Sha256};

use crate::load_settings_cli::{banner_normalized, stages_run};
use crate::runner::stages::{self, Stage};

const INPUT: &[u8] = include_bytes!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../tests/parity/remaining-filament-variants/distinct.3mf"
));
const INPUT_SHA256: &str = "6160c4189456184da68af273937e448f210a06719ade2059cb92f4e7da133aeb";
const WIDTH_LINE: &str = "; external perimeters extrusion width =";

#[test]
fn layer_range_print_extruder_id_columns_collapse_to_base_region() {
    run_case(EditKind::Range, "1,1");
}

#[test]
fn layer_range_print_extruder_id_second_column_matches_native() {
    run_case(EditKind::Range, "2,1");
}

#[test]
fn layer_range_print_extruder_id_single_matches_native() {
    run_case(EditKind::Range, "1");
}

#[test]
fn object_print_extruder_id_columns_match_native() {
    run_case(EditKind::ObjectMetadata, "1,1");
}

#[test]
fn part_print_extruder_id_columns_collapse_to_base_region() {
    run_case(EditKind::PartMetadata, "1,1");
}

#[derive(Clone, Copy)]
enum EditKind {
    Range,
    ObjectMetadata,
    PartMetadata,
}

fn run_case(kind: EditKind, value: &str) {
    let Some(runner) = crate::runner::OrcaRunner::from_env().unwrap() else {
        return;
    };
    let directory = tempfile::Builder::new()
        .prefix("region-variant-override-")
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

    // One targeted `print_extruder_id` edit (height range, object
    // metadata, or part metadata), then a Native re-save so the
    // sliced bytes are Native-written.
    let saved = fs::read(directory.join("saved.3mf")).unwrap();
    let edited = match kind {
        EditKind::Range => add_layer_range(&saved, value),
        EditKind::ObjectMetadata => edit_model_settings(&saved, false, value),
        EditKind::PartMetadata => edit_model_settings(&saved, true, value),
    };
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

    let native_argv: Vec<&str> = vec![
        "--debug",
        "0",
        "--slice",
        "0",
        "--arrange",
        "0",
        "--outputdir",
        "native-output",
        "case.3mf",
    ];
    stages_run(&runner, &directory, &native_argv);
    let native = fs::read(directory.join("native-output/plate_1.gcode")).unwrap();
    let width_blocks = native
        .split(|byte| *byte == b'\n')
        .filter(|line| line.starts_with(WIDTH_LINE.as_bytes()))
        .count();
    assert_eq!(
        width_blocks,
        1,
        "Native did not collapse the region to the base config; artifacts {}",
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
        "ares rejected the region variant argv:\n{}",
        String::from_utf8_lossy(&output.stderr),
    );
    let ares = fs::read(directory.join("ares-output/plate_1.gcode")).unwrap();
    assert_eq!(
        banner_normalized(&native),
        banner_normalized(&ares),
        "print_extruder_id={value} whole-file divergence; artifacts {}",
        directory.display(),
    );
}

fn add_layer_range(saved: &[u8], value: &str) -> Vec<u8> {
    let ranges = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<objects>\n<object id=\"1\">\n<range min_z=\"0\" max_z=\"1.0\">\n<option opt_key=\"layer_height\">0.2</option>\n<option opt_key=\"print_extruder_id\">{value}</option>\n</range>\n</object>\n</objects>\n"
    );
    rewrite_archive(
        saved,
        Some(("Metadata/layer_config_ranges.xml", ranges.as_bytes())),
    )
}

/// Insert one `print_extruder_id` metadata entry as the first child
/// of the first object (or of its first part), matching the position
/// the project writer emits settings in.
fn edit_model_settings(saved: &[u8], part: bool, value: &str) -> Vec<u8> {
    let mut archive = zip::ZipArchive::new(io::Cursor::new(saved)).unwrap();
    let mut updated = Vec::new();
    for index in 0..archive.len() {
        let mut entry = archive.by_index(index).unwrap();
        if entry.name() == "Metadata/model_settings.config" {
            let mut bytes = Vec::new();
            io::copy(&mut entry, &mut bytes).unwrap();
            updated = insert_metadata(&String::from_utf8(bytes).unwrap(), part, value).into_bytes();
        }
    }
    rewrite_archive(saved, Some(("Metadata/model_settings.config", &updated)))
}

/// Copy `saved`, replacing the named entry when it exists and
/// appending it otherwise.
fn rewrite_archive(saved: &[u8], replacement: Option<(&str, &[u8])>) -> Vec<u8> {
    let mut archive = zip::ZipArchive::new(io::Cursor::new(saved)).unwrap();
    let mut writer = zip::ZipWriter::new(io::Cursor::new(Vec::new()));
    let mut replaced = false;
    for index in 0..archive.len() {
        let entry = archive.by_index(index).unwrap();
        let name = entry.name().to_owned();
        match replacement {
            Some((target, payload)) if name == target => {
                let options = zip::write::SimpleFileOptions::default();
                writer.start_file(&name, options).unwrap();
                io::Write::write_all(&mut writer, payload).unwrap();
                replaced = true;
            }
            _ => writer.raw_copy_file(entry).unwrap(),
        }
    }
    if !replaced && let Some((name, payload)) = replacement {
        let options = zip::write::SimpleFileOptions::default();
        writer.start_file(name, options).unwrap();
        io::Write::write_all(&mut writer, payload).unwrap();
    }
    writer.finish().unwrap().into_inner()
}

fn insert_metadata(xml: &str, part: bool, value: &str) -> String {
    let anchor = if part { "<part" } else { "<object" };
    let start = xml.find(anchor).expect("model settings hold the anchor");
    let open_end = xml[start..].find('>').expect("opening tag closes") + start + 1;
    let entry = format!("\n    <metadata key=\"print_extruder_id\" value=\"{value}\"/>");
    let mut updated = String::with_capacity(xml.len() + entry.len());
    updated.push_str(&xml[..open_end]);
    updated.push_str(&entry);
    updated.push_str(&xml[open_end..]);
    updated
}
