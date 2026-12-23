use std::fs;

use ares_core::{ConfigOverrides, GenerationMetadata, SlicerContext};
use serde_json::{Value, json};

use super::{
    OrcaRunner, application, native_api_cli::NativeCase,
    profile_entry::plater_archive::rewrite_archive, repo_root,
};

const H2C_SINGLE: &[u8] = include_bytes!(
    "../../../../../tests/parity/filament-group-flush-mechanisms/h2c_auto_flush_one_filament.3mf"
);
const H2C_DUAL: &[u8] = include_bytes!("../../../../../tests/parity/h2c-stock-nozzles/06-dual.3mf");
const TIQ2: &[u8] = include_bytes!(
    "../../../../../.generated-fixtures/tests/parity/validation/tiq2-type2-enabled.3mf"
);
const ENDER3: &[u8] = include_bytes!("../../../../../tests/parity/orca_cli_ender3.3mf");
const BBL_CUSTOM: &str = "; FEATURE: Custom\n";
const MARLIN_CUSTOM: &str = ";TYPE:Custom\n";
const SLOT_MARKER: &str = "; END_FILAMENT ";
const TIQ2_CONFIG_LINES: [&str; 16] = [
    "; default_nozzle_volume_type = Standard,Standard",
    "; extruder_variant_list = \"Direct Drive Standard\";\"Direct Drive Standard\"",
    "; filament_change_length_nc = 10,10",
    "; filament_dev_ams_drying_ams_limitations = ;",
    "; filament_dev_ams_drying_heat_distortion_temperature = 0,0",
    "; filament_dev_ams_drying_temperature = 0,0",
    "; filament_dev_ams_drying_time = 0,0",
    "; filament_dev_chamber_drying_bed_temperature = 0,0",
    "; filament_dev_chamber_drying_time = 0,0",
    "; filament_dev_drying_cooling_temperature = 0,0",
    "; filament_dev_drying_softening_temperature = 0,0",
    "; filament_prime_volume = 45,45",
    "; filament_prime_volume_nc = 60,60",
    "; initial_layer_fan_speed = -1,-1",
    "; print_extruder_id = 1,2",
    "; printer_extruder_id = 1,1",
];

#[test]
fn stock_h2c_machine_end_uses_the_single_filament() {
    check(
        "h2c-end-single-",
        || with_stock_h2c_end(H2C_SINGLE, false),
        |stream| {
            let (_, footer) = end_parts(stream, BBL_CUSTOM);
            assert!(footer.lines().any(|line| line == "M620.11 P1 I0 B-1 E-14"));
        },
        |stream| end_parts(stream, BBL_CUSTOM).1,
    );
}

#[test]
fn stock_h2c_machine_end_uses_the_active_filament_after_switching_back() {
    check(
        "h2c-end-switch-back-",
        || with_stock_h2c_end(H2C_DUAL, true),
        |stream| {
            let (printed, footer) = end_parts(stream, BBL_CUSTOM);
            let changes = tool_changes(printed).collect::<Vec<_>>();
            assert!(
                changes.ends_with(&["T1", "T0"]),
                "Native changes: {changes:?}"
            );
            assert!(footer.lines().any(|line| line == "M620.11 P1 I0 B-1 E-14"));
        },
        |stream| end_parts(stream, BBL_CUSTOM).1,
    );
}

#[test]
fn non_semm_machine_end_inherits_the_last_configured_filament_slot() {
    check(
        "tiq2-end-last-slot-",
        || with_tiq2_end(&format!("{SLOT_MARKER}{{current_filament_id}}")),
        |stream| {
            let (printed, _) = end_parts(stream, MARLIN_CUSTOM);
            assert_eq!(tool_changes(printed).last(), Some("T0"));
            assert_eq!(end_slot_marker(stream), "; END_FILAMENT 1");
        },
        end_slot_marker,
    );
}

#[test]
fn non_semm_tiq2_config_columns_match_native_complete_output() {
    check(
        "tiq2-config-columns-",
        || with_tiq2_end(""),
        |stream| {
            for line in TIQ2_CONFIG_LINES {
                assert!(
                    stream.lines().any(|actual| actual == line),
                    "Native premise: {line}"
                );
            }
            assert!(
                !stream
                    .lines()
                    .any(|line| line.starts_with("; filament_retract_length_nc = ")),
                "Native omits the nil-policy filament retract override"
            );
        },
        |stream| end_parts(stream, MARLIN_CUSTOM).1,
    );
}

#[test]
fn retained_h2c_machine_end_without_the_alias_matches_native() {
    check(
        "h2c-end-retained-",
        || H2C_SINGLE.to_vec(),
        |_| {},
        |stream| end_parts(stream, BBL_CUSTOM).1,
    );
}

#[test]
fn stock_ender3_machine_end_without_the_alias_matches_native() {
    check(
        "ender3-end-stock-",
        || ENDER3.to_vec(),
        |_| {},
        |stream| end_parts(stream, MARLIN_CUSTOM).1,
    );
}

#[test]
fn semm_end_override_uses_the_active_filament_and_its_extruder_and_nozzle() {
    check_end_aliases(
        "h2c-end-override-",
        BBL_CUSTOM,
        "{current_filament_id} {filament_extruder_id} {current_extruder_id} {current_nozzle_id}",
        "0 0 0 0",
    );
}

#[test]
fn non_semm_end_override_uses_the_last_slots_extruder() {
    check_end_aliases(
        "tiq2-end-extruder-",
        MARLIN_CUSTOM,
        "{current_filament_id} {current_extruder_id} {current_nozzle_id}",
        "1 1 1",
    );
}

#[test]
fn non_semm_end_override_keeps_the_empty_last_slot_as_filament_extruder() {
    check_end_aliases(
        "tiq2-end-filament-extruder-",
        MARLIN_CUSTOM,
        "{current_filament_id} {filament_extruder_id}",
        "1 1",
    );
}

#[test]
fn semm_end_override_keeps_the_active_nozzle() {
    check_end_aliases("h2c-end-nozzle-", BBL_CUSTOM, "{current_nozzle_id}", "0");
}

#[test]
fn non_semm_end_override_keeps_the_last_slots_nozzle() {
    check_end_aliases(
        "tiq2-end-nozzle-",
        MARLIN_CUSTOM,
        "{current_nozzle_id}",
        "1",
    );
}

fn check_end_aliases(prefix: &str, custom: &str, aliases: &str, expected: &str) {
    const MARKER: &str = "; END_ALIASES ";
    let marker = format!("{MARKER}{aliases}");
    check(
        prefix,
        || {
            if custom == BBL_CUSTOM {
                let project = with_stock_h2c_end(H2C_DUAL, true);
                rewrite_archive(&project, |name, text| {
                    rewrite_settings(name, text, |settings| append_end_marker(settings, &marker))
                })
            } else {
                with_tiq2_end(&marker)
            }
        },
        |stream| {
            let (printed, footer) = end_parts(stream, custom);
            let changes = tool_changes(printed).collect::<Vec<_>>();
            assert!(
                changes.ends_with(&["T1", "T0"]),
                "Native changes: {changes:?}"
            );
            assert_eq!(end_marker(footer, MARKER), format!("{MARKER}{expected}"));
        },
        |stream| end_marker(end_parts(stream, custom).1, MARKER),
    );
}

fn with_tiq2_end(marker: &str) -> Vec<u8> {
    rewrite_archive(TIQ2, |name, text| {
        rewrite_settings(name, text, |settings| {
            assert_eq!(settings["single_extruder_multi_material"], "0");
            settings["enable_prime_tower"] = json!("0");
            settings["support_filament"] = json!("1");
            settings["support_interface_filament"] = json!("1");
            let filament_end = settings["filament_end_gcode"].as_array_mut().unwrap();
            assert_eq!(filament_end.len(), 2);
            filament_end[1] = json!("");
            append_end_marker(settings, marker);
        })
    })
}

fn rewrite_settings(name: &str, text: &str, update: impl FnOnce(&mut Value)) -> Option<String> {
    if name != "Metadata/project_settings.config" {
        return None;
    }
    let mut settings = serde_json::from_str(text).unwrap();
    update(&mut settings);
    Some(serde_json::to_string(&settings).unwrap())
}

fn append_end_marker(settings: &mut Value, marker: &str) {
    let source = settings["machine_end_gcode"].as_str().unwrap();
    settings["machine_end_gcode"] = json!(format!("{source}\n{marker}\n"));
}

fn with_stock_h2c_end(project: &[u8], shorter_second_cube: bool) -> Vec<u8> {
    let template = repo_root().join(
        "OrcaSlicer/resources/profiles/BBL/machine/Bambu Lab H2C 0.4 nozzle template machine_end_gcode.json",
    );
    let stock: Value = serde_json::from_slice(&fs::read(template).unwrap()).unwrap();
    rewrite_archive(project, |name, text| match name {
        "Metadata/project_settings.config" => {
            let mut settings: Value = serde_json::from_str(text).unwrap();
            assert_eq!(settings["single_extruder_multi_material"], "1");
            settings["machine_end_gcode"] = stock["machine_end_gcode"].clone();
            Some(serde_json::to_string(&settings).unwrap())
        }
        "3D/3dmodel.model" if shorter_second_cube => {
            let original = r#"transform="1 0 0 0 1 0 0 0 1 115.4 154 5""#;
            let scaled = r#"transform="1 0 0 0 1 0 0 0 0.5 115.4 154 2.5""#;
            assert_eq!(text.matches(original).count(), 1);
            Some(text.replace(original, scaled))
        }
        _ => None,
    })
}

fn check(
    prefix: &str,
    project: impl FnOnce() -> Vec<u8>,
    check_native: impl FnOnce(&str),
    region: impl Fn(&str) -> &str,
) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        crate::native_environment::skipped("Machine end has no optional OrcaRunner");
        return;
    };
    let project = project();
    let case = NativeCase::slice(&runner, &project, prefix);
    check_native(&case.native);
    let native = region(&case.native);
    let api = tokio::runtime::Builder::new_current_thread()
        .build()
        .unwrap()
        .block_on(application::slice_project_plate_validated(
            &project,
            GenerationMetadata::deterministic(2026, 1, 1, 0, 0, 0),
            Some(1),
            &ConfigOverrides::default(),
            SlicerContext::new(0),
        ));
    let cli_path = case.root.join("ares.cli.gcode");
    let cli = application::cli_command()
        .args(["slice", "-o"])
        .arg(&cli_path)
        .arg(case.root.join("input.3mf"))
        .output()
        .unwrap();
    fs::write(case.root.join("ares.cli.stderr"), &cli.stderr).unwrap();
    let api = api.unwrap_or_else(|error| panic!("API at {:?}: {error}", case.root));
    fs::write(case.root.join("ares.api.gcode"), &api).unwrap();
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
    assert_eq!(
        region(std::str::from_utf8(&api).unwrap()),
        native,
        "API at {:?}",
        case.root
    );
    assert_eq!(
        region(std::str::from_utf8(&cli).unwrap()),
        native,
        "CLI at {:?}",
        case.root
    );
}

fn end_parts<'a>(stream: &'a str, custom: &str) -> (&'a str, &'a str) {
    let (printed, footer) = stream.rsplit_once(custom).unwrap();
    let footer = footer.split("; CONFIG_BLOCK_START\n").next().unwrap();
    assert!(!footer.is_empty());
    (printed, footer)
}

fn tool_changes(stream: &str) -> impl Iterator<Item = &str> {
    stream.lines().filter(|line| matches!(*line, "T0" | "T1"))
}

fn end_slot_marker(stream: &str) -> &str {
    let (_, footer) = end_parts(stream, MARLIN_CUSTOM);
    end_marker(footer, SLOT_MARKER)
}

fn end_marker<'a>(footer: &'a str, prefix: &str) -> &'a str {
    let mut markers = footer.lines().filter(|line| line.starts_with(prefix));
    let marker = markers.next().unwrap();
    assert!(markers.next().is_none());
    marker
}
