//! Stored short per-filament vectors against two configured slots.
//!
//! Each case takes the Native-resaved two-slot base and applies a single
//! targeted edit of one stored vector in `Metadata/project_settings.config`
//! (one entry, or a duplicated entry, where two slots are configured).
//! Native expands or recomputes every such vector at CLI compose
//! (`OrcaSlicer.cpp:3516-3548` self-index regeneration, `:3593-3636`
//! settings-id/variant grows, `:3716-3729` expression-group `set_at`
//! writes, `:3855-3862` colour growth with its `:3866` matrix rebuild),
//! so the sliced header must match Native byte for byte (generator line
//! aside) for every shape.

use crate::{
    case_support::cli_compatible_expression_group::stage_installed_cli,
    runner::{
        OrcaRunner,
        stages::{self, Stage},
    },
};
use std::{
    fs,
    io::{Cursor, Read, Write},
    process::Command,
};

#[cfg(unix)]
const TWO_SLOTS: &[u8] =
    include_bytes!("../../../../tests/parity/belt-placement/ir3-v2-single-part-two-slots.3mf");

#[cfg(unix)]
#[test]
fn two_slot_project_baseline_matches_native() {
    assert_stored_shape_matches_native("baseline", None);
}

#[cfg(unix)]
#[test]
fn stored_single_entry_self_index_matches_native() {
    assert_stored_shape_matches_native("self-index [1]", Some(("filament_self_index", &["1"])));
}

#[cfg(unix)]
#[test]
fn stored_duplicate_self_index_matches_native() {
    assert_stored_shape_matches_native(
        "self-index [1,1]",
        Some(("filament_self_index", &["1", "1"])),
    );
}

#[cfg(unix)]
#[test]
fn stored_empty_process_group_matches_native() {
    assert_stored_shape_matches_native(
        "process group [\"\"]",
        Some(("compatible_process_expression_group", &[""])),
    );
}

#[cfg(unix)]
#[test]
fn stored_condition_process_group_matches_native() {
    assert_stored_shape_matches_native(
        "process group [COND]",
        Some(("compatible_process_expression_group", &["COND"])),
    );
}

#[cfg(unix)]
#[test]
fn stored_single_colour_matches_native() {
    // The palette pad and the flush-matrix rebuild are one gated upstream
    // step (OrcaSlicer.cpp:3855-3862, :3866): a one-entry palette must dump
    // the padded palette and the matrix recomputed from it.
    assert_stored_shape_matches_native("colour [#123456]", Some(("filament_colour", &["#123456"])));
}

#[cfg(unix)]
#[test]
fn stored_single_extruder_variant_matches_native() {
    assert_stored_shape_matches_native(
        "extruder variant [Direct Drive Standard]",
        Some(("filament_extruder_variant", &["Direct Drive Standard"])),
    );
}

#[cfg(unix)]
#[test]
fn stored_single_inherits_group_matches_native() {
    assert_stored_shape_matches_native("inherits group [\"\"]", Some(("inherits_group", &[""])));
}

#[cfg(unix)]
#[test]
fn stored_single_different_settings_matches_native() {
    assert_stored_shape_matches_native(
        "different settings [\"\"]",
        Some(("different_settings_to_system", &[""])),
    );
}

#[cfg(unix)]
#[test]
fn stored_single_nozzle_temperature_matches_native() {
    assert_stored_shape_matches_native(
        "nozzle temperature [200]",
        Some(("nozzle_temperature", &["200"])),
    );
}

#[cfg(unix)]
#[test]
fn stored_single_filament_map_matches_native() {
    assert_stored_shape_matches_native("filament map [1]", Some(("filament_map", &["1"])));
}

#[cfg(unix)]
#[test]
fn stored_single_filament_volume_map_matches_native() {
    assert_stored_shape_matches_native(
        "filament volume map [0]",
        Some(("filament_volume_map", &["0"])),
    );
}

#[cfg(unix)]
fn assert_stored_shape_matches_native(case: &str, edit: Option<(&str, &[&str])>) {
    let input = match edit {
        Some((key, values)) => with_stored_values(TWO_SLOTS, key, values),
        None => TWO_SLOTS.to_vec(),
    };
    let (root, native, ares) = run_installed_pair(&input);
    crate::golden::compare_ordered_bytes_generator_only(&native, &ares)
        .unwrap_or_else(|error| panic!("{case}; {error}; {root:?}"));
}

#[cfg(unix)]
fn run_installed_pair(input: &[u8]) -> (std::path::PathBuf, Vec<u8>, Vec<u8>) {
    let runner = OrcaRunner::from_env().unwrap().unwrap();
    let root = tempfile::Builder::new()
        .prefix("stored-short-filament-vectors-")
        .tempdir_in(crate::artifacts::root_from_env().unwrap())
        .unwrap()
        .keep();
    fs::write(root.join("input.3mf"), input).unwrap();
    stages::run(
        runner.bin(),
        [
            "--slice".to_owned(),
            "1".to_owned(),
            "--outputdir".to_owned(),
            "out".to_owned(),
            "input.3mf".to_owned(),
        ],
        Stage::Slice,
        &root,
    )
    .unwrap_or_else(|error| panic!("{error}; {root:?}"));
    let written = root.join("out/plate_1.gcode");
    let native = fs::read(&written).unwrap();
    let bin = stage_installed_cli(&root);
    let result = Command::new(bin)
        .args(["--slice", "1", "--outputdir", "out", "input.3mf"])
        .current_dir(&root)
        .output()
        .unwrap();
    fs::write(root.join("ares.stdout"), result.stdout).unwrap();
    fs::write(root.join("ares.stderr"), result.stderr).unwrap();
    assert!(
        result.status.success(),
        "Ares {:?}; {root:?}",
        result.status
    );
    (root, native, fs::read(written).unwrap())
}

#[cfg(unix)]
fn with_stored_values(source: &[u8], key: &str, values: &[&str]) -> Vec<u8> {
    let mut input = zip::ZipArchive::new(Cursor::new(source)).unwrap();
    let mut output = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for index in 0..input.len() {
        let mut file = input.by_index(index).unwrap();
        let mut bytes = Vec::new();
        file.read_to_end(&mut bytes).unwrap();
        if file.name() == "Metadata/project_settings.config" {
            let mut settings: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
            settings[key] = serde_json::json!(values);
            bytes = serde_json::to_vec(&settings).unwrap();
        }
        output
            .start_file(
                file.name(),
                zip::write::SimpleFileOptions::DEFAULT.compression_method(file.compression()),
            )
            .unwrap();
        output.write_all(&bytes).unwrap();
    }
    output.finish().unwrap().into_inner()
}
