use ares_core::{ConfigOverrides, GenerationMetadata};
use serde_json::{Map, Value, json};
use std::io::{Cursor, Read, Write};

use super::{FOUR_PLA_PROJECT, NativeCase, OrcaRunner};

#[path = "layered_placeholders/filament_columns.rs"]
mod filament_columns;
#[path = "layered_placeholders/generic_dynamic.rs"]
mod generic_dynamic;
#[path = "layered_placeholders/process_columns.rs"]
mod process_columns;

const FILAMENTS: usize = 4;

/// Prints every head, hotend and nozzle placeholder.
fn probe(site: &str, extra: &str) -> String {
    let list = |name: &str, count: usize| {
        (0..count)
            .map(|index| format!("{{{name}[{index}]}}"))
            .collect::<Vec<_>>()
            .join(",")
    };
    format!(
        "; @{site} {extra} ce={{current_extruder}} cf={{current_filament_id}} ceid={{current_extruder_id}} noz={{current_nozzle_id}} hot={{current_hotend}} in={{initial_nozzle_id}} insh={{initial_no_support_hotend}} ff={} fns={} fnh={} nt={} ft={} t={} it={} fm={} fnm={}",
        list("first_filaments", 2),
        list("first_non_support_filaments", 2),
        list("first_non_support_hotend", 2),
        list("nozzle_temperature", FILAMENTS),
        list("first_layer_temperature", FILAMENTS),
        list("temperature", FILAMENTS),
        list("nozzle_temperature_initial_layer", FILAMENTS),
        list("filament_map", FILAMENTS),
        list("filament_nozzle_map", FILAMENTS),
    )
}

fn settings(updates: Value) -> Map<String, Value> {
    let layer = "n={layer_num}";
    let head =
        "n={layer_num} most={most_used_physical_extruder_id} cur={curr_physical_extruder_id}";
    let filament = "fil={filament_extruder_id} n={layer_num}";
    let mut settings = json!({
        "compatible_process_expression_group": vec![""; FILAMENTS],
        "pellet_flow_coefficient": vec!["0.4157"; FILAMENTS],
        "file_start_gcode": probe("FILE", ""),
        "machine_start_gcode": probe("START", ""),
        "filament_start_gcode": vec![probe("FS", filament); FILAMENTS],
        "filament_end_gcode": vec![probe("FE", filament); FILAMENTS],
        "change_filament_gcode": probe("CF", "n={layer_num} old={previous_extruder} new={next_extruder} nh={next_hotend} nn={next_nozzle_id} ov={old_extruder_variant} nv={new_extruder_variant} flush={first_flush_volume} parked={new_extruder_retracted_length}"),
        "before_layer_change_gcode": format!("G92 E0\n{}", probe("BLC", layer)),
        "layer_change_gcode": probe("LC", layer),
        "time_lapse_gcode": probe("TL", head),
        "wrapping_detection_gcode": probe("WR", head),
        "printing_by_object_gcode": probe("PBO", ""),
        "change_extrusion_role_gcode": probe("RC", layer),
        "machine_end_gcode": probe("END", filament),
    });
    let settings = settings.as_object_mut().unwrap();
    settings.extend(updates.as_object().unwrap().clone());
    std::mem::take(settings)
}

/// The four cubes with their heights scaled, so that filaments finish on
/// different layers and move to another head.
fn cubes(updates: Value, heights: [f64; FILAMENTS]) -> Vec<u8> {
    let source = super::super::input::settings_variant(FOUR_PLA_PROJECT, &settings(updates));
    let mut source = zip::ZipArchive::new(Cursor::new(source)).unwrap();
    let mut output = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for index in 0..source.len() {
        let mut member = source.by_index(index).unwrap();
        if member.name() != "3D/3dmodel.model" {
            output.raw_copy_file(member).unwrap();
            continue;
        }
        let mut text = String::new();
        member.read_to_string(&mut text).unwrap();
        for (place, height) in ["115.4 166", "115.4 154", "127.4 166", "127.4 154"]
            .into_iter()
            .zip(heights)
        {
            let from = format!("1 0 0 0 1 0 0 0 1 {place} 5\"");
            assert_eq!(text.matches(&from).count(), 1);
            let to = format!("1 0 0 0 1 0 0 0 {height} {place} {}\"", height * 5.0);
            text = text.replace(&from, &to);
        }
        output
            .start_file(member.name(), zip::write::SimpleFileOptions::default())
            .unwrap();
        output.write_all(text.as_bytes()).unwrap();
    }
    output.finish().unwrap().into_inner()
}

/// Compares the complete G-code with the per-layer map and returns Native's.
fn compare_layered(name: &str, project: &[u8]) -> String {
    let runner = OrcaRunner::from_env()
        .unwrap()
        .expect("Native harness required");
    let native = NativeCase::slice_live_with_override(
        &runner,
        project,
        name,
        &["--enable-filament-dynamic-map=1"],
        ConfigOverrides::from_cli_json(br#"{"enable_filament_dynamic_map":"1"}"#).unwrap(),
    );
    native.compare(GenerationMetadata::deterministic(2026, 11, 10, 2, 0, 0));
    native.native
}

fn compare_static(name: &str, project: &[u8]) -> String {
    let runner = OrcaRunner::from_env()
        .unwrap()
        .expect("Native harness required");
    let native = NativeCase::slice_live_with_override(
        &runner,
        project,
        name,
        &[],
        ConfigOverrides::default(),
    );
    native.compare(GenerationMetadata::deterministic(2026, 11, 10, 2, 0, 0));
    native.native
}

/// The distinct values that one probe site prints for `key`.
fn values<'a>(gcode: &'a str, site: &str, key: &str) -> Vec<&'a str> {
    let marker = format!("; @{site} ");
    let key = format!(" {key}=");
    let mut values = gcode
        .lines()
        .filter(|line| line.starts_with(&marker))
        .map(|line| {
            let value = &line[line.find(&key).unwrap() + key.len()..];
            value.split(' ').next().unwrap()
        })
        .collect::<Vec<_>>();
    values.sort_unstable();
    values.dedup();
    values
}

#[test]
fn h2c_layered_hotend_at_start_and_first_change_matches_native() {
    let project = cubes(json!({}), [1.0, 1.0, 1.0, 0.5]);
    let native = compare_layered("h2c-layered-start-hotend-", &project);
    assert_eq!(values(&native, "FILE", "hot"), ["3"]);
    assert!(values(&native, "FS", "hot").len() > 1);
}

#[test]
fn h2c_static_hotend_at_start_of_generic_two_heads_matches_native() {
    let updates = json!({
        "printer_model": "Generic Two Head",
        "extruder_max_nozzle_count": ["1", "1"],
    });
    let project = cubes(updates, [1.0, 1.0, 1.0, 0.5]);
    let native = compare_static("generic-two-heads-start-hotend-", &project);
    assert_eq!(values(&native, "FILE", "hot"), ["0"]);
}

#[test]
fn h2c_layered_type1_tower_filament_end_nozzle_matches_native() {
    let project = cubes(json!({ "enable_prime_tower": "1" }), [1.0, 1.0, 1.0, 0.5]);
    let native = compare_layered("h2c-layered-type1-end-nozzle-", &project);
    assert!(values(&native, "FE", "noz").len() > 1);
}

const SHORT_LAST_TWO: [f64; FILAMENTS] = [1.0, 1.0, 0.3, 0.6];

#[test]
fn h2c_layered_shared_retraction_follows_the_moved_head() {
    let project = cubes(json!({}), SHORT_LAST_TWO);
    compare_layered("h2c-layered-shared-retraction-", &project);
}

#[test]
fn h2c_layered_shared_retraction_on_a_tower_follows_the_moved_head() {
    let project = cubes(json!({ "enable_prime_tower": "1" }), SHORT_LAST_TWO);
    compare_layered("h2c-layered-tower-shared-retraction-", &project);
}

#[test]
fn h2d_layered_timelapse_and_wrapping_heads_match_native() {
    let updates = json!({
        "printer_model": "Bambu Lab H2D",
        "extruder_max_nozzle_count": ["1", "1"],
        "timelapse_type": "0",
        "farthest_point_timelapse": "0",
        "enable_wrapping_detection": "1",
    });
    let project = cubes(updates, SHORT_LAST_TWO);
    let native = compare_layered("h2d-layered-timelapse-wrapping-head-", &project);
    assert!(values(&native, "TL", "cur").len() > 1);
    assert!(values(&native, "WR", "cur").len() > 1);
}

/// A Type1 tower also prints on layers without a filament change, where the
/// active filament may move to the other head.
fn h2d_smooth_timelapse(updates: Value) -> Value {
    let mut settings = json!({
        "printer_model": "Bambu Lab H2D",
        "extruder_max_nozzle_count": ["1", "1"],
        "enable_prime_tower": "1",
        "timelapse_type": "1",
    });
    settings
        .as_object_mut()
        .unwrap()
        .extend(updates.as_object().unwrap().clone());
    settings
}

#[test]
fn h2d_layered_hotend_follows_the_last_filament_of_the_print() {
    let updates = h2d_smooth_timelapse(json!({ "single_extruder_multi_material": "0" }));
    let project = cubes(updates, [0.4, 0.6, 0.2, 0.2]);
    let native = compare_layered("h2d-layered-last-filament-hotend-", &project);
    assert!(values(&native, "TL", "hot").len() > 1);
}

#[test]
fn h2d_layered_hotend_follows_a_filament_kept_between_layers() {
    let updates = h2d_smooth_timelapse(json!({ "filament_is_support": ["0", "0", "0", "1"] }));
    let project = cubes(updates, [0.4, 0.4, 0.3, 0.6]);
    let native = compare_layered("h2d-layered-kept-filament-hotend-", &project);
    assert!(values(&native, "FE", "hot").len() > 1);
}

#[test]
fn h2c_layered_first_non_support_filaments_match_native() {
    let updates = json!({ "filament_is_support": ["0", "0", "0", "1"] });
    let project = cubes(updates, [1.0, 1.0, 1.0, 0.5]);
    compare_layered("h2c-layered-first-non-support-", &project);
}

const THREE_OBJECT_POOL: &[u8] = include_bytes!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../tests/parity/by-object-first-layer-order/three-object-pool.3mf"
));

/// Prints filament 1, then filament 2, then both by object. The second
/// filament starts on one head and moves to the other for the last object.
fn sequential_objects(updates: Value) -> Vec<u8> {
    let source = super::super::input::settings_variant(FOUR_PLA_PROJECT, &settings(updates));
    let mut source = zip::ZipArchive::new(Cursor::new(source)).unwrap();
    let mut pool = zip::ZipArchive::new(Cursor::new(THREE_OBJECT_POOL)).unwrap();
    let mut output = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let is_model = |name: &str| name.starts_with("3D/") || name == "Metadata/model_settings.config";
    for index in 0..source.len() {
        let member = source.by_index(index).unwrap();
        if !is_model(member.name()) {
            output.raw_copy_file(member).unwrap();
        }
    }
    for index in 0..pool.len() {
        let mut member = pool.by_index(index).unwrap();
        let name = member.name().to_owned();
        if !is_model(&name) {
            continue;
        }
        let mut text = String::new();
        member.read_to_string(&mut text).unwrap();
        if name == "3D/3dmodel.model" {
            for (from, to) in [
                ("60 60 0\"", "230 120 0\""),
                ("128 128 0\"", "60 60 0\""),
                ("200 128 1.5\"", "60 190 1.5\""),
            ] {
                assert_eq!(text.matches(from).count(), 1);
                text = text.replace(from, to);
            }
            let items = text
                .lines()
                .filter(|line| line.trim_start().starts_with("<item "))
                .collect::<Vec<_>>();
            let reversed = items.iter().rev().copied().collect::<Vec<_>>();
            text = text.replace(&items.join("\n"), &reversed.join("\n"));
        } else if name == "Metadata/model_settings.config" {
            let object = text.find("<object id=\"6\"").unwrap();
            let part = object + text[object..].find("<part ").unwrap();
            let filament = "\"extruder\" value=\"1\"";
            let at = part + text[part..].find(filament).unwrap();
            text.replace_range(at..at + filament.len(), "\"extruder\" value=\"2\"");
        }
        output
            .start_file(name, zip::write::SimpleFileOptions::default())
            .unwrap();
        output.write_all(text.as_bytes()).unwrap();
    }
    output.finish().unwrap().into_inner()
}

#[test]
fn h2c_layered_first_filaments_of_each_object_match_native() {
    let project = sequential_objects(json!({ "print_sequence": "by object" }));
    let native = compare_layered("h2c-layered-first-filaments-by-object-", &project);
    assert_eq!(values(&native, "FILE", "ff"), ["0,1"]);
}

#[test]
fn generic_two_heads_tower_interface_temperature_matches_native() {
    let updates = json!({
        "printer_model": "Generic Two Head",
        "extruder_max_nozzle_count": ["1", "1"],
        "enable_prime_tower": "1",
    });
    let project = cubes(updates, SHORT_LAST_TWO);
    let native = compare_static("generic-two-heads-interface-temperature-", &project);
    assert!(values(&native, "CF", "nt").len() > 1);
    assert!(values(&native, "FS", "nt").len() > 1);
}

const SINGLE_HEAD_TOWER: &[u8] = include_bytes!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../tests/parity/by-object-filament-header/ordinary-by-layer-tower.3mf"
));

/// The project saves one temperature for its three filaments.
#[test]
fn single_head_tower_interface_temperature_matches_native() {
    let updates = json!({
        "enable_tower_interface_features": "1",
        "change_filament_gcode": probe("CF", ""),
        "filament_start_gcode": vec![probe("FS", ""); 3],
    });
    let project =
        super::super::input::settings_variant(SINGLE_HEAD_TOWER, updates.as_object().unwrap());
    let native = compare_static("single-head-interface-temperature-", &project);
    assert!(values(&native, "CF", "nt").len() > 1);
    assert!(values(&native, "FS", "nt").len() > 1);
}

const SINGLE_HEAD_CONTACT_TOWER: &[u8] = include_bytes!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../tests/parity/mixed-filament-runtime/parts-type2-tower.3mf"
));

#[test]
fn single_head_tower_interface_temperature_on_type1_matches_native() {
    let updates = json!({
        "wipe_tower_type": "type1",
        "prime_tower_skip_points": "0",
        "enable_tower_interface_features": "1",
        "filament_adhesiveness_category": ["0", "100", "0"],
        "change_filament_gcode": probe("CF", ""),
    });
    let project = super::super::input::settings_variant(
        SINGLE_HEAD_CONTACT_TOWER,
        updates.as_object().unwrap(),
    );
    let native = compare_static("single-head-type1-interface-temperature-", &project);
    assert!(values(&native, "CF", "t").len() > 1);
    assert!(values(&native, "CF", "ft").len() > 1);
}
