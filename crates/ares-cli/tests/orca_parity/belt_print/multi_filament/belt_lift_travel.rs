use serde_json::{Map, Value, json};

use crate::object_emission_cases::belt_print::{self, rewrite_project};

const STANDARD: &[u8] =
    include_bytes!("../../../../../../tests/parity/belt-placement/independent-heads-standard.3mf");
const ACROSS_BRIM: &[u8] =
    include_bytes!("../../../../../../tests/parity/belt-placement/across-brim.3mf");
const TWO_COLOUR: &[u8] = include_bytes!("../../../../../../tests/parity/semm-ramming/R1.3mf");

fn edited(base: &[u8], edits: impl Fn(&mut Map<String, Value>)) -> Vec<u8> {
    rewrite_project(base, |member, bytes| {
        if member != "Metadata/project_settings.config" {
            return bytes;
        }
        let mut config: Map<String, Value> = serde_json::from_slice(&bytes).unwrap();
        edits(&mut config);
        serde_json::to_vec(&config).unwrap()
    })
}

fn compare(label: &str, base: &[u8], edits: impl Fn(&mut Map<String, Value>)) {
    belt_print::compare_project_with_native(label, edited(base, edits), |_| {});
}

#[test]
fn belt_and_normal_lifts_with_unknown_position_match_native() {
    for z_hop in ["Spiral Lift", "Slope Lift"] {
        compare(
            &format!("belt-lift-{z_hop}-unknown-position"),
            STANDARD,
            |config| {
                config.insert("print_sequence".into(), json!("by object"));
                config.insert("enable_belt_purge_tower".into(), json!("1"));
                config.insert("z_hop_types".into(), json!([z_hop, z_hop]));
                config.insert("z_hop".into(), json!(["0.4", "0.4"]));
                config.insert("gcode_comments".into(), json!("1"));
                config.insert("change_filament_gcode".into(), json!("G1 X10 Y10 F3000\n"));
            },
        );
        compare(
            &format!("normal-lift-{z_hop}-unknown-position"),
            TWO_COLOUR,
            |config| {
                config.insert("print_sequence".into(), json!("by layer"));
                config.insert("z_hop_types".into(), json!([z_hop, z_hop]));
                config.insert("z_hop".into(), json!(["0.4", "0.4"]));
                config.insert("gcode_comments".into(), json!("1"));
                config.insert("change_filament_gcode".into(), json!("G1 X10 Y10 F3000\n"));
            },
        );
    }
}

#[test]
fn belt_initial_layer_travel_speed_is_pointwise_and_restates_once() {
    compare("belt-pointwise-travel-by-object", ACROSS_BRIM, |config| {
        config.insert("print_sequence".into(), json!("by object"));
        config.insert("z_hop_types".into(), json!(["Auto Lift", "Spiral Lift"]));
        config.insert("z_hop".into(), json!(["1"]));
        config.insert("retract_length_toolchange".into(), json!(["2"]));
        config.insert("initial_layer_travel_speed".into(), json!("50"));
    });
    compare("belt-pointwise-travel-by-layer", STANDARD, |config| {
        config.insert("print_sequence".into(), json!("by layer"));
        config.insert("z_hop".into(), json!(["0.2"]));
        config.insert("retraction_length".into(), json!(["0"]));
        config.insert("retract_when_changing_layer".into(), json!(["0"]));
        config.insert("initial_layer_travel_speed".into(), json!("50"));
        config.insert(
            "printing_by_object_gcode".into(),
            json!("; next\nG1 X5 Y5 F6000\n"),
        );
    });
}
