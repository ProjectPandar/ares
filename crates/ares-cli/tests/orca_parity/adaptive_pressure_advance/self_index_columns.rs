//! `AdaptivePAProcessor.cpp:52-68` + `GCode.cpp:9788-9790`: enablement across
//! all filament columns and lazy per-`config_index` interpolator lookup when
//! `filament_self_index` maps a printed filament to a different column index.

use std::io::{Cursor, Read, Write};

use serde_json::{Value, json};
use zip::{ZipArchive, ZipWriter, write::SimpleFileOptions};

use crate::{
    OrcaRunner,
    runner::{native_api_cli::NativeCase, repo_root},
};

const MODEL_COL_0: &str = "0.020,5,1000\n0.025,10,1000\n0.030,20,1000\n\
0.035,5,5000\n0.042,10,5000\n0.050,20,5000";
const MODEL_COL_1: &str = "0.015,4,1500\n0.028,15,1500\n\
0.040,4,8000\n0.065,15,8000";

fn build_reordered_project(object_extruder: &str, adaptive: [&str; 2]) -> Vec<u8> {
    let source =
        std::fs::read(repo_root().join("tests/parity/object-layer-ranges/baseline.3mf")).unwrap();
    let mut archive = ZipArchive::new(Cursor::new(source)).unwrap();
    let mut writer = ZipWriter::new(Cursor::new(Vec::new()));
    let options = SimpleFileOptions::default();

    for index in 0..archive.len() {
        let mut entry = archive.by_index(index).unwrap();
        let name = entry.name().to_owned();
        if name == "Metadata/project_settings.config" {
            let mut bytes = Vec::new();
            entry.read_to_end(&mut bytes).unwrap();
            let mut cfg: Value = serde_json::from_slice(&bytes).unwrap();
            expand_two_filaments(cfg.as_object_mut().unwrap());
            let map = cfg.as_object_mut().unwrap();
            map.insert("gcode_flavor".into(), json!("klipper"));
            map.insert("enable_prime_tower".into(), json!("0"));
            map.insert("filament_self_index".into(), json!(["2", "1"]));
            map.insert("enable_pressure_advance".into(), json!(["1", "1"]));
            map.insert("pressure_advance".into(), json!(["0.04", "0.04"]));
            map.insert(
                "adaptive_pressure_advance".into(),
                json!([adaptive[0], adaptive[1]]),
            );
            map.insert(
                "adaptive_pressure_advance_model".into(),
                json!([MODEL_COL_0, MODEL_COL_1]),
            );
            writer.start_file(&name, options).unwrap();
            writer
                .write_all(&serde_json::to_vec_pretty(&cfg).unwrap())
                .unwrap();
        } else if name == "Metadata/model_settings.config" {
            let mut text = String::new();
            entry.read_to_string(&mut text).unwrap();
            let updated = text.replace(
                "<metadata key=\"extruder\" value=\"1\" />",
                &format!("<metadata key=\"extruder\" value=\"{object_extruder}\" />"),
            );
            assert!(updated.contains(&format!("value=\"{object_extruder}\"")));
            writer.start_file(&name, options).unwrap();
            writer.write_all(updated.as_bytes()).unwrap();
        } else {
            writer.raw_copy_file(entry).unwrap();
        }
    }
    writer.finish().unwrap().into_inner()
}

fn expand_two_filaments(cfg: &mut serde_json::Map<String, Value>) {
    let keys: Vec<String> = cfg
        .iter()
        .filter_map(|(key, value)| {
            let arr = value.as_array()?;
            (arr.len() == 1 && is_filament_array_key(key)).then(|| key.clone())
        })
        .collect();
    for key in keys {
        let first = cfg[&key].as_array().unwrap()[0].clone();
        cfg.insert(key, Value::Array(vec![first.clone(), first]));
    }
    cfg.insert("filament_colour".into(), json!(["#FCE94F", "#00AE42"]));
    cfg.insert("flush_volumes_matrix".into(), json!(["0", "0", "0", "0"]));
    cfg.insert(
        "flush_volumes_vector".into(),
        json!(["140", "140", "140", "140"]),
    );
    if let Some(group) = cfg.get_mut("inherits_group").and_then(Value::as_array_mut)
        && group.len() == 3
    {
        let filament_group = group[2].clone();
        group.push(filament_group);
    }
}

fn is_filament_array_key(key: &str) -> bool {
    key.starts_with("filament_")
        || key.starts_with("nozzle_temperature")
        || key.starts_with("hot_plate_temp")
        || key.starts_with("cool_plate_temp")
        || key.starts_with("eng_plate_temp")
        || key.starts_with("textured_plate_temp")
        || key.starts_with("supertack_plate_temp")
        || key.starts_with("fan_")
        || key.starts_with("overhang_fan_")
        || key.starts_with("slow_down_")
        || key.starts_with("close_fan_")
        || key.starts_with("full_fan_")
        || key.starts_with("additional_cooling_")
        || key.starts_with("reduce_fan_")
        || key.starts_with("internal_bridge_fan_")
        || key.starts_with("support_material_interface_fan_")
        || key.starts_with("top_surface_fan_")
        || key.starts_with("enable_pressure_advance")
        || key.starts_with("pressure_advance")
        || key.starts_with("adaptive_pressure_advance")
        || key.starts_with("enable_overhang_bridge_fan")
        || key.starts_with("during_print_exhaust_fan_speed")
        || key.starts_with("complete_print_exhaust_fan_speed")
        || key.starts_with("activate_air_filtration")
        || key.starts_with("chamber_temperature")
        || key.starts_with("default_filament_")
        || key.starts_with("required_nozzle_HRC")
        || key.starts_with("temperature_vitrification")
        || key.starts_with("idle_temperature")
}

fn verify(label: &str, object_extruder: &str, adaptive: [&str; 2], expected_pa: &str) {
    let Some(runner) = OrcaRunner::from_env().unwrap_or_else(|error| panic!("{error}")) else {
        return;
    };
    let project = build_reordered_project(object_extruder, adaptive);
    let case = NativeCase::slice(&runner, &project, &format!("adaptive-pa-{label}-"));
    assert!(
        case.native.contains(expected_pa),
        "expected Native reference to emit `{expected_pa}` ({:?})",
        case.root
    );
    assert!(
        !case.native.contains("; PA_CHANGE:"),
        "expected Native reference to consume PA_CHANGE markers ({:?})",
        case.root
    );
    case.compare(ares_core::GenerationMetadata::deterministic(
        2026, 12, 26, 0, 0, 0,
    ));
}

#[test]
fn reordered_self_index_both_columns_enabled() {
    verify(
        "reordered-both",
        "1",
        ["1", "1"],
        "SET_PRESSURE_ADVANCE ADVANCE=0.015",
    );
}

#[test]
fn reordered_self_index_t0_maps_to_enabled_column_1() {
    verify(
        "reordered-t0-col1",
        "1",
        ["0", "1"],
        "SET_PRESSURE_ADVANCE ADVANCE=0.015",
    );
}

#[test]
fn reordered_self_index_t1_maps_to_enabled_column_0() {
    verify(
        "reordered-t1-col0",
        "2",
        ["1", "0"],
        "SET_PRESSURE_ADVANCE ADVANCE=0.02",
    );
}
