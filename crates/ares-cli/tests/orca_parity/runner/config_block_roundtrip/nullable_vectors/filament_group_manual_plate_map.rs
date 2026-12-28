//! `PartPlate.cpp:385-395`, `OrcaSlicer.cpp:6888-6907`: plate filament map shapes.
use std::fs;

use ares_core::GenerationMetadata;
use serde_json::{Value, json};

use super::super::super::native_api_cli::NativeCase;
use crate::OrcaRunner;
use crate::runner::{application, profile_entry::plater_archive::rewrite_archive, stages};

const PROJECT: &[u8] = include_bytes!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../tests/parity/type1-nozzle-change-markers/same-head.3mf"
));

const FILAMENT_IDS: [&str; 8] = [
    "outer_wall_filament_id",
    "inner_wall_filament_id",
    "sparse_infill_filament_id",
    "internal_solid_filament_id",
    "top_surface_filament_id",
    "bottom_surface_filament_id",
    "support_filament",
    "support_interface_filament",
];

fn metadata() -> GenerationMetadata {
    GenerationMetadata::deterministic(2026, 12, 29, 0, 0, 0)
}

fn project(mode: &str, plate_map: &str, printed: &str) -> Vec<u8> {
    rewrite_archive(PROJECT, |name, text| match name {
        "Metadata/project_settings.config" => {
            let mut settings: Value = serde_json::from_str(text).unwrap();
            settings["filament_map_mode"] = json!(mode);
            settings["prime_tower_skip_points"] = json!("0");
            for key in FILAMENT_IDS {
                settings[key] = json!("0");
            }
            if printed == "both" {
                settings["outer_wall_filament_id"] = json!("2");
            }
            Some(settings.to_string())
        }
        "Metadata/model_settings.config" => {
            let extruder = if printed == "p2" { "2" } else { "1" };
            Some(
                text.replace(
                    r#"<metadata key="extruder" value="1"/>"#,
                    &format!(r#"<metadata key="extruder" value="{extruder}"/>"#),
                )
                .replace(
                    r#"<metadata key="filament_map_mode" value="Manual"/>"#,
                    &format!(r#"<metadata key="filament_map_mode" value="{mode}"/>"#),
                )
                .replace(
                    r#"<metadata key="filament_maps" value="1 1"/>"#,
                    &format!(r#"<metadata key="filament_maps" value="{plate_map}"/>"#),
                ),
            )
        }
        _ => None,
    })
}

#[test]
fn empty_plate_map_manual_falls_back_for_validation() {
    let runner = OrcaRunner::from_env()
        .unwrap()
        .expect("Native harness required");
    for printed in ["p1", "p2", "both"] {
        let project = project("Manual", "", printed);
        let case =
            NativeCase::slice_live(&runner, &project, &format!("manual-map-empty-{printed}-"));
        case.compare(metadata());
    }
}

#[test]
fn short_plate_map_manual_checks_used_slots() {
    let runner = OrcaRunner::from_env()
        .unwrap()
        .expect("Native harness required");
    let one_filament = project("Manual", "1", "p1");
    let case = NativeCase::slice_live(&runner, &one_filament, "manual-map-short-one-");
    case.compare(metadata());

    let both = project("Manual", "1", "both");
    compare_refusal(&both, "manual-map-short-both-", 188);
}

#[test]
fn too_long_plate_map_keeps_extra_entries() {
    let runner = OrcaRunner::from_env()
        .unwrap()
        .expect("Native harness required");
    for (plate_map, printed) in [("1 1 1", "p1"), ("1 2 1", "both"), ("2 2 2", "p2")] {
        let project = project("Manual", plate_map, printed);
        let case =
            NativeCase::slice_live(&runner, &project, &format!("manual-map-long-{printed}-"));
        case.compare(metadata());
    }
}

fn compare_refusal(project: &[u8], prefix: &str, code: i32) {
    let runner = OrcaRunner::from_env()
        .unwrap()
        .expect("Native harness required");
    let root = tempfile::Builder::new()
        .prefix(prefix)
        .tempdir_in(crate::artifacts::root_from_env().unwrap())
        .unwrap()
        .keep();
    let input = root.join("input.3mf");
    let out = root.join("native");
    fs::write(&input, project).unwrap();
    fs::create_dir(&out).unwrap();
    let native = stages::run_live(
        runner.bin(),
        [
            "--slice".into(),
            "0".into(),
            "--outputdir".into(),
            out.to_str().unwrap().into(),
            input.to_str().unwrap().into(),
        ],
        stages::Stage::Slice,
        &root,
    )
    .unwrap_err()
    .captured
    .unwrap();
    assert_eq!(native.code, Some(code), "{root:?}");
    let ares_out = root.join("ares.gcode");
    let cli = application::cli_command()
        .current_dir(&root)
        .args(["slice", "-o"])
        .arg(&ares_out)
        .arg(&input)
        .output()
        .unwrap();
    fs::write(root.join("ares.stderr"), &cli.stderr).unwrap();
    assert_eq!(cli.status.code(), native.code, "{root:?}");
    assert_eq!(cli.stdout, native.stdout);
    assert_eq!(cli.stderr, native.stderr);
    assert!(!ares_out.exists());
}
