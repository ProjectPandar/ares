use serde_json::{Map, Value, json};

use crate::object_emission_cases::belt_print::{compare_project_with_native, rewrite_project};

/// `Print::brim_flow` (`Print.cpp:3085`) takes the nozzle of the outer wall filament.
#[test]
fn brim_uses_the_nozzle_of_the_second_filament() {
    let input = rewrite_project(&super::project(2, 2, false, &[], &[]), |member, bytes| {
        if member != "Metadata/project_settings.config" {
            return bytes;
        }
        let mut config: Map<String, Value> = serde_json::from_slice(&bytes).unwrap();
        for value in config.values_mut() {
            if let Some([only]) = value.as_array().map(Vec::as_slice) {
                *value = json!([only, only]);
            }
        }
        for (key, value) in [
            ("bridge_line_width", json!("0.35")),
            ("filament_map", json!(["1", "2"])),
            ("flush_volumes_matrix", json!(vec!["0"; 8])),
            ("flush_volumes_vector", json!(vec!["140"; 8])),
            ("initial_layer_line_width", json!("100%")),
            ("nozzle_diameter", json!(["0.4", "0.6"])),
            ("print_extruder_id", json!(["1", "2"])),
        ] {
            config.insert(key.to_owned(), value);
        }
        serde_json::to_vec(&config).unwrap()
    });
    compare_project_with_native("belt-second-nozzle-brim", input, |native| {
        assert!(native.lines().any(|line| line == ";TYPE:Brim"));
    });
}
