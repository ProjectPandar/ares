//! Saved projects without some project keys, or without the whole
//! `project_settings.config`. The CLI reads them back as follows:
//! - `printer_model` is created empty (`OrcaSlicer.cpp:1804`).
//! - The old bed exclusion stays empty, so it differs from the `0x0` default
//!   and every plate is centred (`OrcaSlicer.cpp:187-191,1900,4433-4436,4654-4690`).
//! - `filament_colour` is grown and the flush matrix rebuilt, with empty rows
//!   and columns for mixed slots (`OrcaSlicer.cpp:3855-3867,3982-4001`).
//! - `inherits_group` is created for every action (`OrcaSlicer.cpp:3203-3204`).
//! - `filament_self_index` follows the loaded filament count
//!   (`OrcaSlicer.cpp:3516-3546`).
//! - `filament_type` sizes the temperature placeholders (`GCode.cpp:10926-10934`).
//! - Absent per-variant options are completed, then laid out per variant
//!   (`OrcaSlicer.cpp:4250-4259`).
//! - An unnamed printer matches no compatible printer (`OrcaSlicer.cpp:2958-3003`).
#![cfg(target_os = "linux")]

use std::{
    collections::BTreeMap,
    fs,
    io::{Cursor, Read, Write},
    path::Path,
    process::Command,
};

use serde_json::Value;

use crate::{
    artifacts, golden::compare_ordered_bytes_generator_only,
    native_wall_clock::result_comparison_bytes, runner::OrcaRunner,
};

const PROJECT_SETTINGS: &str = "Metadata/project_settings.config";
const PROCESS: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../OrcaSlicer/resources/profiles/BBL/process/0.20mm Standard @BBL X1C.json"
);
const ENDER: &[u8] =
    include_bytes!("../../../../tests/parity/per-object-draft-shield/overlap-single.3mf");
const ENDER_SINGLE: &[u8] =
    include_bytes!("../../../../tests/parity/arachne-unsupported-wall-last/attached-stack.3mf");
const TWO_PLATES: &[u8] =
    include_bytes!("../../../../tests/parity/custom-gcode-overview/two-plates.3mf");
const MK4: &[u8] = include_bytes!("../../../../tests/parity/rear-seam-visibility/rear-target.3mf");
const KOBRA: &[u8] =
    include_bytes!("../../../../tests/parity/validation/exclude-outline-jitter.3mf");
const THREE_FILAMENTS: &[u8] =
    include_bytes!("../../../../tests/parity/mixed-filament-runtime/fixed-empty-split.3mf");
const SECOND_FILAMENT: &[u8] =
    include_bytes!("../../../../tests/parity/saved-precise-seam-volumes/dormant.3mf");
const H2C: &[u8] = include_bytes!("../../../../tests/parity/h2c-stock-nozzles/02-right.3mf");

const EXPORT_SETTINGS: &[&str] = &["--export-settings", "out/s.json"];
const EXPORT_3MF: &[&str] = &["--export-3mf", "o.3mf"];
const SLICE: &[&str] = &["--slice", "1"];

#[test]
fn missing_printer_model_is_created_empty() {
    for (route, args) in [
        ("settings", EXPORT_SETTINGS),
        ("export", EXPORT_3MF),
        ("slice", SLICE),
        ("sliced-export", &["--slice", "1", "--export-3mf", "o.3mf"]),
    ] {
        let input = without_keys(ENDER_SINGLE, &["printer_model"]);
        compare(&format!("printer-model-{route}"), &input, args);
    }
}

#[test]
fn missing_bed_exclusion_centres_every_plate() {
    let two_plates = without_keys(TWO_PLATES, &["bed_exclude_area"]);
    compare("exclusion-two-plates-export", &two_plates, EXPORT_3MF);
    compare(
        "exclusion-two-plates-settings",
        &two_plates,
        EXPORT_SETTINGS,
    );
    let overlap = without_keys(ENDER, &["bed_exclude_area"]);
    compare("exclusion-one-plate-export", &overlap, EXPORT_3MF);
    let anchorless = without_keys(ENDER, &["bed_exclude_area", "wipe_tower_x", "wipe_tower_y"]);
    compare(
        "exclusion-anchorless-settings",
        &anchorless,
        EXPORT_SETTINGS,
    );
    let mk4 = without_keys(MK4, &["bed_exclude_area"]);
    compare("exclusion-slice", &mk4, SLICE);
}

#[test]
fn missing_project_settings_uses_the_default_bed() {
    let two_plates = without_settings(TWO_PLATES);
    compare("absent-two-plates-export", &two_plates, EXPORT_3MF);
    compare(
        "absent-arranged-export",
        &two_plates,
        &["--arrange", "1", "--export-3mf", "o.3mf"],
    );
    let kobra = without_settings(KOBRA);
    compare("absent-outside-plate-settings", &kobra, EXPORT_SETTINGS);
    let ender = without_settings(ENDER);
    compare(
        "absent-process-settings",
        &ender,
        &[
            "--load-settings",
            PROCESS,
            "--export-settings",
            "out/s.json",
        ],
    );
    compare_exit("absent-slice", &ender, SLICE, 205);
}

#[test]
fn missing_project_settings_refresh_empties_the_filament_index() {
    let input = without_settings(THREE_FILAMENTS);
    compare(
        "absent-uptodate-settings",
        &input,
        &["--uptodate", "--export-settings", "out/s.json"],
    );
    compare(
        "absent-uptodate-export",
        &input,
        &["--uptodate", "--export-3mf", "o.3mf"],
    );
}

#[test]
fn missing_filament_names_refresh_gives_every_variant_the_first_filament() {
    let input = without_keys(SECOND_FILAMENT, &["filament_settings_id"]);
    compare(
        "names-uptodate-settings",
        &input,
        &["--uptodate", "--export-settings", "out/s.json"],
    );
    compare(
        "names-uptodate-export",
        &input,
        &["--uptodate", "--export-3mf", "o.3mf"],
    );
    compare(
        "names-uptodate-slice",
        &input,
        &["--uptodate", "--slice", "1"],
    );
    compare(
        "names-uptodate-sliced",
        &input,
        &["--uptodate", "--slice", "1", "--export-3mf", "out/o.3mf"],
    );
}

#[test]
fn missing_filament_colour_leaves_mixed_slots_out_of_the_flush_matrix() {
    let input = without_keys(THREE_FILAMENTS, &["filament_colour"]);
    compare("colour-settings", &input, EXPORT_SETTINGS);
    compare("colour-export", &input, EXPORT_3MF);
    compare(
        "colour-process-settings",
        &input,
        &[&["--load-settings", PROCESS][..], EXPORT_SETTINGS].concat(),
    );
}

#[test]
fn missing_inherits_group_is_created_in_a_sliced_export() {
    let input = without_keys(ENDER_SINGLE, &["inherits_group"]);
    compare(
        "inherits-sliced-export",
        &input,
        &["--slice", "1", "--export-3mf", "o.3mf"],
    );
}

#[test]
fn missing_filament_type_sizes_temperature_placeholders() {
    let input = without_keys(SECOND_FILAMENT, &["filament_type"]);
    compare("filament-type-slice", &input, SLICE);
}

#[test]
fn missing_printer_name_rejects_info() {
    let input = without_keys(H2C, &["printer_settings_id"]);
    compare_exit("unnamed-printer-info", &input, &["--info"], 239);
}

struct Run {
    exit: Option<i32>,
    stdout: Vec<u8>,
    stderr: Vec<u8>,
    files: BTreeMap<String, Vec<u8>>,
}

fn compare(label: &str, input: &[u8], route: &[&str]) {
    compare_exit(label, input, route, 0);
}

fn compare_exit(label: &str, input: &[u8], route: &[&str], exit: i32) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = tempfile::Builder::new()
        .prefix(&format!("missing-project-keys-{label}-"))
        .tempdir_in(artifacts::root_from_env().unwrap())
        .unwrap()
        .keep();
    // Ares takes no output directory for a refreshed sliced export.
    let outputdir: &[&str] = if route.contains(&"out/o.3mf") {
        &[]
    } else {
        &["--outputdir", "out"]
    };
    let run = |bin: &Path, engine: &str| {
        let cwd = root.join(engine);
        fs::create_dir_all(cwd.join("out")).unwrap();
        fs::write(cwd.join("input.3mf"), input).unwrap();
        let output = crate::runner::native_command::output(
            Command::new(bin)
                .current_dir(&cwd)
                .args(["--debug", "0"])
                .args(outputdir)
                .args(route)
                .arg("input.3mf")
                .env_remove("DISPLAY")
                .env_remove("WAYLAND_DISPLAY"),
        );
        fs::write(cwd.join("stdout"), &output.stdout).unwrap();
        fs::write(cwd.join("stderr"), &output.stderr).unwrap();
        let files = fs::read_dir(cwd.join("out"))
            .unwrap()
            .map(|entry| {
                let path = entry.unwrap().path();
                let name = path.file_name().unwrap().to_string_lossy().into_owned();
                (name, fs::read(path).unwrap())
            })
            .collect();
        Run {
            exit: output.status.code(),
            stdout: output.stdout,
            stderr: output.stderr,
            files,
        }
    };
    let native = run(runner.bin(), "native");
    let ares = run(Path::new(env!("CARGO_BIN_EXE_ares")), "ares");
    let context = format!("{label}; {root:?}");
    assert_eq!(native.exit, Some(exit), "Native exit: {context}");
    assert_eq!(ares.exit, native.exit, "exit: {context}");
    for (channel, ares, native) in [
        ("stdout", &ares.stdout, &native.stdout),
        ("stderr", &ares.stderr, &native.stderr),
    ] {
        assert_eq!(
            String::from_utf8_lossy(ares),
            String::from_utf8_lossy(native),
            "{channel}: {context}"
        );
    }
    assert_eq!(
        ares.files.keys().collect::<Vec<_>>(),
        native.files.keys().collect::<Vec<_>>(),
        "inventory: {context}"
    );
    for (name, expected) in &native.files {
        let actual = &ares.files[name];
        let context = format!("{name}: {context}");
        match name.rsplit_once('.').map(|(_, extension)| extension) {
            Some("gcode") => compare_ordered_bytes_generator_only(expected, actual)
                .unwrap_or_else(|error| panic!("{context}: {error}")),
            Some("3mf") => compare_projects(actual, expected, &context),
            _ if name == "result.json" => assert_eq!(
                result_comparison_bytes(actual),
                result_comparison_bytes(expected),
                "{context}"
            ),
            _ => assert_eq!(parse(actual), parse(expected), "{context}"),
        }
    }
}

fn compare_projects(actual: &[u8], expected: &[u8], context: &str) {
    let settings = |archive| parse(&member(archive, PROJECT_SETTINGS));
    assert_eq!(settings(actual), settings(expected), "{context}");
    let placements = |archive| {
        String::from_utf8(member(archive, "3D/3dmodel.model"))
            .unwrap()
            .lines()
            .filter(|line| line.contains("<item "))
            .map(str::to_owned)
            .collect::<Vec<_>>()
    };
    assert_eq!(placements(actual), placements(expected), "{context}");
}

fn parse(bytes: &[u8]) -> Value {
    serde_json::from_slice(bytes).unwrap()
}

fn member(archive: &[u8], name: &str) -> Vec<u8> {
    let mut archive = zip::ZipArchive::new(Cursor::new(archive)).unwrap();
    let mut bytes = Vec::new();
    archive
        .by_name(name)
        .unwrap()
        .read_to_end(&mut bytes)
        .unwrap();
    bytes
}

fn without_settings(base: &[u8]) -> Vec<u8> {
    rewrite(base, |_| None)
}

fn without_keys(base: &[u8], keys: &[&str]) -> Vec<u8> {
    rewrite(base, |bytes| {
        let mut settings = parse(&bytes);
        let fields = settings.as_object_mut().unwrap();
        for key in keys {
            fields.remove(*key).unwrap();
        }
        Some(serde_json::to_vec(&settings).unwrap())
    })
}

fn rewrite(base: &[u8], edit: impl Fn(Vec<u8>) -> Option<Vec<u8>>) -> Vec<u8> {
    let mut archive = zip::ZipArchive::new(Cursor::new(base)).unwrap();
    let mut writer = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for index in 0..archive.len() {
        let mut entry = archive.by_index(index).unwrap();
        let name = entry.name().to_owned();
        let mut bytes = Vec::new();
        entry.read_to_end(&mut bytes).unwrap();
        let bytes = if name == PROJECT_SETTINGS {
            let Some(bytes) = edit(bytes) else { continue };
            bytes
        } else {
            bytes
        };
        writer
            .start_file(name, zip::write::SimpleFileOptions::default())
            .unwrap();
        writer.write_all(&bytes).unwrap();
    }
    writer.finish().unwrap().into_inner()
}
