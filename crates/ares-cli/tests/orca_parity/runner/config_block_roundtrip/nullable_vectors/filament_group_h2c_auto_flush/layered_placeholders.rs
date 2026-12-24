use ares_core::{ConfigOverrides, GenerationMetadata};
use serde_json::{Map, Value, json};
use std::io::{Cursor, Read, Write};

use super::{FOUR_PLA_PROJECT, NativeCase, OrcaRunner};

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
