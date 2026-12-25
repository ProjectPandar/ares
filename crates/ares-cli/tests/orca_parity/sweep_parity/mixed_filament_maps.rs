//! ToolOrdering.cpp:1799-1805,3054-3086: non-BBL multi-extruder printers write
//! back `filament_nozzle_map` and `filament_volume_map` even with mixed slots.

use std::{
    fs,
    io::{Cursor, Read, Write},
};

use super::{compare_slice, temp_root};
use crate::runner::{OrcaRunner, repo_root};

fn expand_to_3_mixed(cfg: &mut serde_json::Map<String, serde_json::Value>, sublayer: &str) {
    let keys: Vec<String> = cfg
        .iter()
        .filter_map(|(k, v)| {
            let arr = v.as_array()?;
            if arr.len() != 2 {
                return None;
            }
            let is_fil = k.starts_with("filament_")
                || matches!(
                    k.as_str(),
                    "nozzle_temperature"
                        | "nozzle_temperature_initial_layer"
                        | "nozzle_temperature_range_high"
                        | "nozzle_temperature_range_low"
                        | "hot_plate_temp"
                        | "hot_plate_temp_initial_layer"
                        | "cool_plate_temp"
                        | "cool_plate_temp_initial_layer"
                        | "eng_plate_temp"
                        | "eng_plate_temp_initial_layer"
                        | "textured_plate_temp"
                        | "textured_plate_temp_initial_layer"
                        | "fan_max_speed"
                        | "fan_min_speed"
                        | "fan_cooling_layer_time"
                        | "overhang_fan_speed"
                        | "overhang_fan_threshold"
                        | "close_fan_the_first_x_layers"
                        | "full_fan_speed_layer"
                        | "slow_down_for_layer_cooling"
                        | "slow_down_layer_time"
                        | "slow_down_min_speed"
                        | "dont_slow_down_outer_wall"
                        | "enable_overhang_bridge_fan"
                        | "support_material_interface_fan_speed"
                        | "temperature_vitrification"
                        | "idle_temperature"
                        | "enable_pressure_advance"
                        | "pressure_advance"
                        | "default_filament_colour"
                );
            is_fil.then(|| k.clone())
        })
        .collect();
    for key in keys {
        if let Some(arr) = cfg.get_mut(&key).and_then(serde_json::Value::as_array_mut) {
            let first = arr[0].clone();
            arr.push(first);
        }
    }
    cfg.insert(
        "flush_volumes_matrix".to_owned(),
        serde_json::json!(vec!["140"; 18]),
    );
    cfg.insert(
        "flush_volumes_vector".to_owned(),
        serde_json::json!(vec!["140"; 6]),
    );
    cfg.insert(
        "filament_colour".to_owned(),
        serde_json::json!(["#F2754E", "#00FF00", "#96A53B"]),
    );
    cfg.insert(
        "filament_is_mixed".to_owned(),
        serde_json::json!(["0", "0", "1"]),
    );
    cfg.insert(
        "filament_mixed_components".to_owned(),
        serde_json::json!(["", "", "1,2"]),
    );
    cfg.insert(
        "filament_mixed_sublayer_ratios".to_owned(),
        serde_json::json!(["", "", "0.5,0.5"]),
    );
    cfg.insert(
        "enable_mixed_color_sublayer".to_owned(),
        serde_json::json!(sublayer),
    );
    cfg.insert("enable_prime_tower".to_owned(), serde_json::json!("0"));
    for key in ["inherits_group", "different_settings_to_system"] {
        if let Some(arr) = cfg.get_mut(key).and_then(serde_json::Value::as_array_mut) {
            while arr.len() < 5 {
                arr.push(serde_json::json!(""));
            }
        }
    }
}

fn patch_project(base: &[u8], sublayer: &str) -> Vec<u8> {
    let mut reader = zip::ZipArchive::new(Cursor::new(base)).unwrap();
    let mut out = Cursor::new(Vec::new());
    {
        let mut writer = zip::ZipWriter::new(&mut out);
        for index in 0..reader.len() {
            let mut file = reader.by_index(index).unwrap();
            let name = file.name().to_owned();
            let mut data = Vec::new();
            file.read_to_end(&mut data).unwrap();
            if name == "Metadata/project_settings.config" {
                let mut cfg: serde_json::Value = serde_json::from_slice(&data).unwrap();
                expand_to_3_mixed(cfg.as_object_mut().unwrap(), sublayer);
                data = serde_json::to_vec_pretty(&cfg).unwrap();
            } else if name == "Metadata/model_settings.config" {
                let xml = String::from_utf8(data).unwrap();
                let injected = "<object id=\"2\">\n    <metadata key=\"extruder\" value=\"3\"/>";
                data = xml.replacen("<object id=\"2\">", injected, 1).into_bytes();
            }
            let options = zip::write::SimpleFileOptions::default()
                .compression_method(zip::CompressionMethod::Deflated);
            writer.start_file(name, options).unwrap();
            writer.write_all(&data).unwrap();
        }
        writer.finish().unwrap();
    }
    out.into_inner()
}

fn check_case(label: &str, sublayer: &str) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = temp_root(&format!("mixed-filament-maps-{label}-"));
    let base =
        fs::read(repo_root().join("tests/parity/brim-collision-volumes/j1-per-extruder.3mf"))
            .unwrap();
    let project = patch_project(&base, sublayer);
    let input = root.join("input.3mf");
    fs::write(&input, project).unwrap();
    let argv = [
        "--slice".into(),
        "0".into(),
        "--outputdir".into(),
        "out".into(),
        input.into_os_string(),
    ];
    compare_slice(&runner, &root, &argv);
}

#[test]
fn mixed_filament_maps_non_bbl_dual_extruder_whole_layer_matches_native() {
    check_case("j1-whole", "0");
}

#[test]
fn mixed_filament_maps_non_bbl_dual_extruder_sublayer_matches_native() {
    check_case("j1-sublayer", "1");
}
