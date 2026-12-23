//! First-layer startup temperatures (`GCode.cpp:4386,4465,5581-5613`).
use std::{
    fs,
    io::{Cursor, Read, Write},
};

use ares_core::{ConfigOverrides, GenerationMetadata, SlicerContext};
use serde_json::{Value, json};

use super::{OrcaRunner, application, native_api_cli::NativeCase};

const SNAPMAKER: &[u8] = include_bytes!("../../../../../tests/parity/arachne/default-prisms.3mf");
const TOOL_CHANGE: &str = "Metadata/custom_gcode_per_layer.xml";
const TOOL_CHANGE_XML: &str = r#"<?xml version="1.0" encoding="utf-8"?>
<custom_gcodes_per_layer>
<plate>
<plate_info id="1"/>
<layer top_z="0.6" type="2" extruder="2" color="" extra=""/>
<mode value="MultiAsSingle"/>
</plate>
</custom_gcodes_per_layer>
"#;

#[test]
fn custom_tool_change_writer_set_keeps_the_temperature_suffix() {
    let project = project(false, false, None);
    check("toolchange-temperature-", &project, |native| {
        assert!(
            native
                .lines()
                .any(|line| line == "M104 S200 T0 ; set nozzle temperature"),
            "Native startup suffix: {native:?}"
        );
        assert!(native.lines().any(|line| line == "T1"));
    });
}

#[test]
fn single_extruder_multi_material_start_uses_the_initial_extruder() {
    let project = project(true, false, Some(with_first_object_extruder_two));
    check("semm-start-temperature-", &project, |native| {
        let first = native
            .lines()
            .find(|line| line.starts_with("M104 ") || line.starts_with("M109 "))
            .unwrap();
        assert_eq!(first, "M104 S230 ; set nozzle temperature");
        assert!(native.lines().any(|line| line == "T1"));
    });
}

#[test]
fn ooze_prevention_start_uses_the_initial_extruder() {
    let project = project(false, true, Some(with_first_object_extruder_two));
    check("ooze-start-temperature-", &project, |native| {
        let temperatures = native
            .lines()
            .filter(|line| line.starts_with("M104 ") || line.starts_with("M109 "))
            .take(2)
            .collect::<Vec<_>>();
        assert_eq!(
            temperatures,
            [
                "M104 S200 T0 ; set nozzle temperature",
                "M104 S230 T1 ; set nozzle temperature"
            ]
        );
        assert!(native.lines().any(|line| line == "T1"));
    });
}

fn project(
    single_extruder_multi_material: bool,
    ooze_prevention: bool,
    model_edit: Option<fn(&str) -> String>,
) -> Vec<u8> {
    let extra = (!single_extruder_multi_material && !ooze_prevention && model_edit.is_none())
        .then_some((TOOL_CHANGE, TOOL_CHANGE_XML));
    rewrite_project(
        SNAPMAKER,
        |settings| {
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
                ("nozzle_temperature", json!(["200", "230", "200", "200"])),
                (
                    "nozzle_temperature_initial_layer",
                    json!(["200", "230", "200", "200"]),
                ),
                ("idle_temperature", json!(["0", "0", "0", "0"])),
                ("standby_temperature_delta", json!("-5")),
                (
                    "single_extruder_multi_material",
                    json!(if single_extruder_multi_material {
                        "1"
                    } else {
                        "0"
                    }),
                ),
                (
                    "ooze_prevention",
                    json!(if ooze_prevention { "1" } else { "0" }),
                ),
                ("enable_prime_tower", json!("0")),
                ("enable_support", json!("0")),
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
        },
        model_edit,
        extra,
    )
}

fn with_first_object_extruder_two(text: &str) -> String {
    let marker =
        "<metadata key=\"name\" value=\"wide.stl\"/>\n    <metadata key=\"extruder\" value=\"1\"/>";
    assert_eq!(text.matches(marker).count(), 1);
    text.replace(
        marker,
        "<metadata key=\"name\" value=\"wide.stl\"/>\n    <metadata key=\"extruder\" value=\"2\"/>",
    )
}

fn rewrite_project(
    source: &[u8],
    mut settings: impl FnMut(&mut Value),
    model: Option<fn(&str) -> String>,
    extra: Option<(&str, &str)>,
) -> Vec<u8> {
    let mut archive = zip::ZipArchive::new(Cursor::new(source)).unwrap();
    let mut output = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for index in 0..archive.len() {
        let mut member = archive.by_index(index).unwrap();
        let name = member.name().to_owned();
        let compression = member.compression();
        let mut bytes = Vec::new();
        member.read_to_end(&mut bytes).unwrap();
        let bytes = match name.as_str() {
            "Metadata/project_settings.config" => {
                let mut value: Value = serde_json::from_slice(&bytes).unwrap();
                settings(&mut value);
                serde_json::to_vec(&value).unwrap()
            }
            "Metadata/model_settings.config" => model
                .map(|edit| edit(std::str::from_utf8(&bytes).unwrap()).into_bytes())
                .unwrap_or(bytes),
            _ => bytes,
        };
        output
            .start_file(
                name,
                zip::write::SimpleFileOptions::DEFAULT.compression_method(compression),
            )
            .unwrap();
        output.write_all(&bytes).unwrap();
    }
    if let Some((name, text)) = extra {
        output
            .start_file(name, zip::write::SimpleFileOptions::DEFAULT)
            .unwrap();
        output.write_all(text.as_bytes()).unwrap();
    }
    output.finish().unwrap().into_inner()
}

fn check(prefix: &str, project: &[u8], native_premise: impl FnOnce(&str)) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        crate::native_environment::skipped("start temperature needs a Native oracle");
        return;
    };
    let case = NativeCase::slice(&runner, project, prefix);
    native_premise(&case.native);
    let api = tokio::runtime::Builder::new_current_thread()
        .build()
        .unwrap()
        .block_on(application::slice_project_plate_validated(
            project,
            GenerationMetadata::deterministic(2026, 1, 1, 0, 0, 0),
            Some(1),
            &ConfigOverrides::default(),
            SlicerContext::new(0),
        ))
        .unwrap_or_else(|error| panic!("API at {:?}: {error}", case.root));
    fs::write(case.root.join("ares.api.gcode"), &api).unwrap();
    let cli_path = case.root.join("ares.cli.gcode");
    let cli = application::cli_command()
        .args(["slice", "-o"])
        .arg(&cli_path)
        .arg(case.root.join("input.3mf"))
        .output()
        .unwrap();
    fs::write(case.root.join("ares.cli.stderr"), &cli.stderr).unwrap();
    assert!(
        cli.status.success(),
        "CLI at {:?}: {}",
        case.root,
        String::from_utf8_lossy(&cli.stderr)
    );
    let cli = fs::read(&cli_path).unwrap();
    crate::golden::compare_ordered_bytes_generator_only(case.native.as_bytes(), &api)
        .unwrap_or_else(|error| panic!("API {prefix} complete output: {error}; {:?}", case.root));
    crate::golden::compare_ordered_bytes_generator_only(case.native.as_bytes(), &cli)
        .unwrap_or_else(|error| panic!("CLI {prefix} complete output: {error}; {:?}", case.root));
}
