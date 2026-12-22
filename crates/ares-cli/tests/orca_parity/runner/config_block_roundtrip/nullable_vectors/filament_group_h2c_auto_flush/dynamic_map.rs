use ares_core::{ConfigOverrides, GenerationMetadata};
use serde_json::json;
use std::io::{Cursor, Read, Write};

use super::{FOUR_PLA_PROJECT, NativeCase, OrcaRunner, maps};

#[test]
fn h2c_auto_flush_four_pla_dynamic_map_matches_native() {
    let runner = OrcaRunner::from_env()
        .unwrap()
        .expect("Native harness required");
    let overrides =
        ConfigOverrides::from_cli_json(br#"{"enable_filament_dynamic_map":"1"}"#).unwrap();
    let update = json!({
        "compatible_process_expression_group": vec![""; 4],
        "pellet_flow_coefficient": vec!["0.4157"; 4],
    });
    let project =
        super::super::input::settings_variant(FOUR_PLA_PROJECT, update.as_object().unwrap());
    let native = NativeCase::slice_live_with_override(
        &runner,
        &project,
        "h2c-auto-flush-four-pla-dynamic-",
        &["--enable-filament-dynamic-map=1"],
        overrides,
    );
    assert!(
        native
            .native
            .lines()
            .any(|line| line == "; enable_filament_dynamic_map = 1")
    );
    assert_eq!(maps(&native.native), ["2,2,2,1", "0,0,0,0", "3,2,1,0"]);
    native.compare(GenerationMetadata::deterministic(2026, 11, 10, 2, 0, 0));
}

fn height_varying_project(tower: bool) -> Vec<u8> {
    let update = json!({
        "compatible_process_expression_group": vec![""; 4],
        "pellet_flow_coefficient": vec!["0.4157"; 4],
        "enable_prime_tower": if tower { "1" } else { "0" },
        "before_layer_change_gcode": "; BLC n={layer_num} map={filament_map[0]},{filament_map[1]},{filament_map[2]},{filament_map[3]} noz={current_nozzle_id} hot={current_hotend}",
        "layer_change_gcode": "; LC n={layer_num} map={filament_map[0]},{filament_map[1]},{filament_map[2]},{filament_map[3]} noz={current_nozzle_id} hot={current_hotend}",
        "filament_start_gcode": vec![
            "; FS fil={filament_extruder_id} cur={current_filament_id} ext={current_extruder_id} noz={current_nozzle_id} hot={current_hotend} map={filament_map[0]},{filament_map[1]},{filament_map[2]},{filament_map[3]}";
            4
        ],
        "filament_end_gcode": vec![
            "; FE fil={filament_extruder_id} cur={current_filament_id} ext={current_extruder_id} noz={current_nozzle_id} hot={current_hotend} map={filament_map[0]},{filament_map[1]},{filament_map[2]},{filament_map[3]}";
            4
        ],
        "change_filament_gcode": "; CF old={previous_extruder} new={next_extruder} oh={current_hotend} nh={next_hotend} on={current_nozzle_id} nn={next_nozzle_id} map={filament_map[0]},{filament_map[1]},{filament_map[2]},{filament_map[3]}",
        "machine_end_gcode": "; ME fil={filament_extruder_id} cur={current_filament_id} ext={current_extruder_id} noz={current_nozzle_id} hot={current_hotend} map={filament_map[0]},{filament_map[1]},{filament_map[2]},{filament_map[3]}",
    });
    let settings =
        super::super::input::settings_variant(FOUR_PLA_PROJECT, update.as_object().unwrap());
    let mut source = zip::ZipArchive::new(Cursor::new(settings)).unwrap();
    let mut output = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for index in 0..source.len() {
        let mut member = source.by_index(index).unwrap();
        let from = match member.name() {
            "3D/3dmodel.model" => "1 0 0 0 1 0 0 0 1 127.4 154 5",
            _ => {
                output.raw_copy_file(member).unwrap();
                continue;
            }
        };
        let mut text = String::new();
        member.read_to_string(&mut text).unwrap();
        assert_eq!(text.matches(from).count(), 1);
        output
            .start_file(member.name(), zip::write::SimpleFileOptions::default())
            .unwrap();
        output
            .write_all(
                text.replace(from, "1 0 0 0 1 0 0 0 0.5 127.4 154 2.5")
                    .as_bytes(),
            )
            .unwrap();
    }
    output.finish().unwrap().into_inner()
}

#[test]
fn h2c_auto_flush_height_varying_dynamic_map_matches_native() {
    let runner = OrcaRunner::from_env()
        .unwrap()
        .expect("Native harness required");
    let overrides =
        ConfigOverrides::from_cli_json(br#"{"enable_filament_dynamic_map":"1"}"#).unwrap();
    let project = height_varying_project(false);
    let native = NativeCase::slice_live_with_override(
        &runner,
        &project,
        "h2c-auto-flush-height-vary-dynamic-",
        &["--enable-filament-dynamic-map=1"],
        overrides,
    );
    assert!(
        native
            .native
            .lines()
            .any(|line| line == "; enable_filament_dynamic_map = 1")
    );
    native.compare(GenerationMetadata::deterministic(2026, 11, 10, 2, 0, 0));
}

#[test]
fn h2c_auto_flush_height_varying_dynamic_tower_matches_native() {
    let runner = OrcaRunner::from_env()
        .unwrap()
        .expect("Native harness required");
    let overrides =
        ConfigOverrides::from_cli_json(br#"{"enable_filament_dynamic_map":"1"}"#).unwrap();
    let project = height_varying_project(true);
    let native = NativeCase::slice_live_with_override(
        &runner,
        &project,
        "h2c-auto-flush-height-vary-dynamic-tower-",
        &["--enable-filament-dynamic-map=1"],
        overrides,
    );
    assert!(
        native
            .native
            .lines()
            .any(|line| line == "; enable_filament_dynamic_map = 1")
    );
    assert!(
        native
            .native
            .lines()
            .any(|line| line == "; enable_prime_tower = 1")
    );
    assert!(
        native
            .native
            .lines()
            .any(|line| line == "; CP TOOLCHANGE START")
    );
    native.compare(GenerationMetadata::deterministic(2026, 11, 10, 2, 0, 0));
}

const POOL_FLIP_PROJECT: &[u8] = include_bytes!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../tests/parity/by-object-first-layer-order/pool-flip.3mf"
));

fn sequential_dynamic_project(tower: bool) -> Vec<u8> {
    let update = serde_json::json!({
        "print_sequence": "by object",
        "compatible_process_expression_group": vec![""; 4],
        "pellet_flow_coefficient": vec!["0.4157"; 4],
        "enable_prime_tower": if tower { "1" } else { "0" },
        "wipe_tower_type": "type1",
        "before_layer_change_gcode": "; BLC obj={current_object_idx} n={layer_num} map={filament_map[0]},{filament_map[1]},{filament_map[2]},{filament_map[3]} noz={current_nozzle_id} hot={current_hotend}",
        "layer_change_gcode": "; LC obj={current_object_idx} n={layer_num} map={filament_map[0]},{filament_map[1]},{filament_map[2]},{filament_map[3]} noz={current_nozzle_id} hot={current_hotend}",
        "filament_start_gcode": vec![
            "; FS obj={current_object_idx} fil={filament_extruder_id} cur={current_filament_id} ext={current_extruder_id} noz={current_nozzle_id} hot={current_hotend} map={filament_map[0]},{filament_map[1]},{filament_map[2]},{filament_map[3]}";
            4
        ],
        "filament_end_gcode": vec![
            "; FE obj={current_object_idx} fil={filament_extruder_id} cur={current_filament_id} ext={current_extruder_id} noz={current_nozzle_id} hot={current_hotend} map={filament_map[0]},{filament_map[1]},{filament_map[2]},{filament_map[3]}";
            4
        ],
        "change_filament_gcode": "; CF obj={current_object_idx} old={previous_extruder} new={next_extruder} oh={current_hotend} nh={next_hotend} on={current_nozzle_id} nn={next_nozzle_id} map={filament_map[0]},{filament_map[1]},{filament_map[2]},{filament_map[3]}",
        "machine_end_gcode": "; ME fil={filament_extruder_id} cur={current_filament_id} ext={current_extruder_id} noz={current_nozzle_id} hot={current_hotend} map={filament_map[0]},{filament_map[1]},{filament_map[2]},{filament_map[3]}",
    });
    let settings =
        super::super::input::settings_variant(FOUR_PLA_PROJECT, update.as_object().unwrap());
    let mut source = zip::ZipArchive::new(Cursor::new(settings)).unwrap();
    let mut pool = zip::ZipArchive::new(Cursor::new(POOL_FLIP_PROJECT)).unwrap();
    let mut output = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for index in 0..source.len() {
        let member = source.by_index(index).unwrap();
        if matches!(
            member.name(),
            "3D/3dmodel.model" | "3D/_rels/3dmodel.model.rels" | "Metadata/model_settings.config"
        ) || member.name().starts_with("3D/Objects/")
        {
            continue;
        }
        output.raw_copy_file(member).unwrap();
    }
    for name in [
        "3D/3dmodel.model",
        "3D/_rels/3dmodel.model.rels",
        "3D/Objects/Object 1_1.model",
        "3D/Objects/Object 2_2.model",
        "Metadata/model_settings.config",
    ] {
        let mut member = pool.by_name(name).unwrap();
        output
            .start_file(name, zip::write::SimpleFileOptions::default())
            .unwrap();
        if name == "3D/3dmodel.model" {
            let mut text = String::new();
            member.read_to_string(&mut text).unwrap();
            text = text.replace(
                "transform=\"1 0 0 0 1 0 0 0 1 128 128 0\"",
                "transform=\"1 0 0 0 1 0 0 0 1 60 60 0\"",
            );
            text = text.replace(
                "transform=\"1 0 0 0 1 0 0 0 1 200 128 1.5\"",
                "transform=\"1 0 0 0 1 0 0 0 1 60 190 1.5\"",
            );
            output.write_all(text.as_bytes()).unwrap();
        } else {
            std::io::copy(&mut member, &mut output).unwrap();
        }
    }
    output.finish().unwrap().into_inner()
}

#[test]
fn h2c_auto_flush_sequential_dynamic_map_matches_native() {
    let runner = OrcaRunner::from_env()
        .unwrap()
        .expect("Native harness required");
    let overrides =
        ConfigOverrides::from_cli_json(br#"{"enable_filament_dynamic_map":"1"}"#).unwrap();
    let project = sequential_dynamic_project(false);
    let native = NativeCase::slice_live_with_override(
        &runner,
        &project,
        "h2c-auto-flush-sequential-dynamic-",
        &["--enable-filament-dynamic-map=1"],
        overrides,
    );
    assert!(
        native
            .native
            .lines()
            .any(|line| line == "; print_sequence = by object")
    );
    native.compare(GenerationMetadata::deterministic(2026, 11, 10, 2, 0, 0));
}

#[test]
fn h2c_auto_flush_sequential_dynamic_tower_matches_native() {
    let runner = OrcaRunner::from_env()
        .unwrap()
        .expect("Native harness required");
    let overrides =
        ConfigOverrides::from_cli_json(br#"{"enable_filament_dynamic_map":"1"}"#).unwrap();
    let project = sequential_dynamic_project(true);
    let native = NativeCase::slice_live_with_override(
        &runner,
        &project,
        "h2c-auto-flush-sequential-dynamic-tower-",
        &["--enable-filament-dynamic-map=1"],
        overrides,
    );
    assert!(
        native
            .native
            .lines()
            .any(|line| line == "; print_sequence = by object")
    );
    native.compare(GenerationMetadata::deterministic(2026, 11, 10, 2, 0, 0));
}
