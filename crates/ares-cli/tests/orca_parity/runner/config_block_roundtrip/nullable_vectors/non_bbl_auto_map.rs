//! ToolOrdering.cpp:1796–1805,3079–3090: used-only extruder maps and full nozzle maps.
use super::super::project_catalog_supply::{native_with_args, produce};
use crate::runner::{OrcaRunner, application};
use ares_core::{ConfigOverrides, GenerationMetadata, ProfileSliceRequest, SlicerContext};
use serde_json::{Value, json};
use std::{
    collections::BTreeMap,
    fs,
    io::{Cursor, Read, Write},
};

const KEYS: [&str; 4] = [
    "filament_map",
    "filament_volume_map",
    "filament_nozzle_map",
    "filament_map_2",
];

fn settings(bytes: &[u8]) -> Vec<u8> {
    let mut settings: Value = serde_json::from_slice(bytes).unwrap();
    for (key, value) in settings.as_object_mut().unwrap() {
        if key.starts_with("filament_")
            && let Some(values) = value.as_array_mut()
        {
            assert_eq!(values.len(), 1, "single-filament source {key}");
            values.resize(4, values[0].clone());
        }
    }
    for (key, value) in [
        ("printer_model", json!("Snapmaker U1")),
        ("nozzle_diameter", json!(vec!["0.4"; 4])),
        ("extruder_type", json!(vec!["Direct Drive"; 4])),
        ("extruder_colour", json!(vec!["#F2754E"; 4])),
        ("extruder_max_nozzle_count", json!(["1"])),
        ("nozzle_volume_type", json!(vec!["Standard"; 4])),
        ("print_extruder_id", json!(["1", "2", "3", "4"])),
        (
            "print_extruder_variant",
            json!(vec!["Direct Drive Standard"; 4]),
        ),
        ("filament_self_index", json!(["1", "2", "3", "4"])),
        ("filament_map", json!(vec!["1"; 4])),
        ("filament_nozzle_map", json!(vec!["0"; 4])),
        ("filament_volume_map", json!(vec!["0"; 4])),
        ("inherits_group", json!(vec![""; 6])),
        ("different_settings_to_system", json!(vec![""; 6])),
        ("flush_multiplier", json!(vec!["1"; 4])),
        ("machine_start_gcode", json!("G28\n")),
        ("machine_end_gcode", json!("M104 S0\nM140 S0\n")),
    ] {
        settings[key] = value;
    }
    settings["flush_volumes_matrix"] = Value::Array(
        (0..64)
            .map(|index| {
                let value = if index % 16 / 4 == index % 4 {
                    "0"
                } else {
                    "280"
                };
                json!(value)
            })
            .collect(),
    );
    serde_json::to_vec(&settings).unwrap()
}

fn project(used: usize) -> Vec<u8> {
    let source = include_bytes!("../../../../../../../tests/parity/arachne/default-prisms.3mf");
    let mut archive = zip::ZipArchive::new(Cursor::new(source)).unwrap();
    let mut output = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for index in 0..archive.len() {
        let mut member = archive.by_index(index).unwrap();
        let mut bytes = Vec::new();
        member.read_to_end(&mut bytes).unwrap();
        if member.name() == "Metadata/project_settings.config" {
            bytes = settings(&bytes);
        } else if member.name() == "Metadata/model_settings.config" {
            let text = String::from_utf8(bytes).unwrap();
            let selector = "<metadata key=\"extruder\" value=\"1\"/>";
            assert_eq!(text.matches(selector).count(), 3);
            bytes = text
                .replace(
                    selector,
                    &format!("<metadata key=\"extruder\" value=\"{used}\"/>"),
                )
                .into_bytes();
        }
        output
            .start_file(member.name(), zip::write::SimpleFileOptions::DEFAULT)
            .unwrap();
        output.write_all(&bytes).unwrap();
    }
    output.finish().unwrap().into_inner()
}

fn fields(bytes: &[u8]) -> BTreeMap<String, String> {
    let values = std::str::from_utf8(bytes)
        .unwrap()
        .lines()
        .filter_map(|line| line.strip_prefix("; ")?.split_once(" = "))
        .filter(|(key, _)| KEYS.contains(key))
        .map(|(key, value)| (key.to_owned(), value.to_owned()))
        .collect::<BTreeMap<_, _>>();
    assert_eq!(values.len(), KEYS.len());
    values
}

fn check(used: usize) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let supply = produce(&runner);
    let root = runner.work.join(format!("non-bbl-auto-unused-map-{used}"));
    fs::create_dir(&root).unwrap();
    let project = project(used);
    let project_path = root.join("input.3mf");
    fs::write(&project_path, &project).unwrap();
    let native = native_with_args(
        &runner,
        &project_path,
        Some(&supply.join("native")),
        &format!("native-{used}"),
        &[],
    );
    fs::write(root.join("native.gcode"), &native).unwrap();
    let catalog_json = fs::read_to_string(supply.join("catalog.json")).unwrap();
    let selection_json = r#"{"from_project":true,"uptodate":false}"#.to_owned();
    let overrides = ConfigOverrides::default();
    let api = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap()
        .block_on(ares_core::slice_with_profiles_validated(
            &project,
            ProfileSliceRequest {
                filename: "project.3mf",
                catalog_json: &catalog_json,
                selection_json: &selection_json,
                plate: None,
                overrides: &overrides,
                placement: ares_core::Placement::None,
            },
            GenerationMetadata::deterministic(2026, 8, 27, 0, 0, 0),
            SlicerContext::new(0),
        ))
        .unwrap();
    fs::write(root.join("ares.api.gcode"), &api).unwrap();
    let cli_path = root.join("ares.cli.gcode");
    let output = application::cli_command()
        .args(["slice", "--project-preset-catalog"])
        .arg(supply.join("catalog.json"))
        .arg("-o")
        .arg(&cli_path)
        .arg(&project_path)
        .output()
        .unwrap();
    fs::write(root.join("ares.cli.stdout"), &output.stdout).unwrap();
    fs::write(root.join("ares.cli.stderr"), &output.stderr).unwrap();
    fs::write(
        root.join("ares.cli.exit"),
        format!("{:?}\n", output.status.code()),
    )
    .unwrap();
    assert!(output.status.success(), "CLI: {root:?}");
    let cli = fs::read(cli_path).unwrap();
    let native_fields = fields(&native);
    let api_fields = fields(&api);
    let cli_fields = fields(&cli);
    let usage = std::str::from_utf8(&native)
        .unwrap()
        .lines()
        .find_map(|line| line.strip_prefix("; filament used [mm] = "))
        .unwrap();
    let actual_used = usage
        .split(',')
        .enumerate()
        .filter(|(_, amount)| amount.trim().parse::<f64>().unwrap() > 0.0)
        .map(|(index, _)| index + 1)
        .collect::<Vec<_>>();
    let api_difference = crate::golden::compare_ordered_bytes_generator_only(&native, &api)
        .err()
        .map(|error| error.to_string());
    let cli_difference = crate::golden::compare_ordered_bytes_generator_only(&native, &cli)
        .err()
        .map(|error| error.to_string());
    fs::write(
        root.join("map-comparison.json"),
        serde_json::to_vec_pretty(&json!({
            "used_logical_filament": used, "native_usage_mm": usage,
            "native": native_fields, "public_api": api_fields, "cli": cli_fields,
            "strict_whole_api": api_difference,
            "strict_whole_cli": cli_difference,
            "whole_output_parity_claimed": true
        }))
        .unwrap(),
    )
    .unwrap();
    assert_eq!(actual_used, [used], "Native logical usage: {root:?}");
    assert_eq!(native_fields["filament_nozzle_map"], "0,1,2,3");
    assert_eq!(
        native_fields["filament_map"],
        if used == 1 { "1,1,1,1" } else { "1,2,1,1" }
    );
    assert_eq!(api_fields, native_fields, "public API maps: {root:?}");
    assert_eq!(cli_fields, native_fields, "CLI maps: {root:?}");
    assert_eq!(api_difference, None, "public API whole output: {root:?}");
    assert_eq!(cli_difference, None, "CLI whole output: {root:?}");
}

#[test]
fn non_bbl_auto_map_keeps_three_unused_filament_assignments() {
    check(1);
}

#[test]
fn non_bbl_auto_map_changes_only_the_used_second_filament() {
    check(2);
}
