use super::{SHORT_LAST_TWO, compare_layered, cubes, sequential_objects, values};
use serde_json::{Value, json};

/// Each filament defines both Standard (head 1) and High Flow (head 2) columns
/// with distinct temperatures, flow, volumetric limit, retraction, wipe, PA and
/// cooling values. Some retract overrides are `nil` so the machine-slot fallback
/// (`slot_machine_indices`) is exercised alongside explicit overrides.
fn filament_columns(updates: Value) -> Value {
    let mut settings = json!({
        "nozzle_volume_type": ["Standard", "High Flow"],
        "filament_self_index": ["1", "1", "2", "2", "3", "3", "4", "4"],
        "filament_extruder_variant": [
            "Direct Drive Standard", "Direct Drive High Flow",
            "Direct Drive Standard", "Direct Drive High Flow",
            "Direct Drive Standard", "Direct Drive High Flow",
            "Direct Drive Standard", "Direct Drive High Flow",
        ],
        "nozzle_temperature": ["201", "202", "203", "204", "205", "206", "207", "208"],
        "nozzle_temperature_initial_layer": ["211", "212", "213", "214", "215", "216", "217", "218"],
        "nozzle_temperature_range_high": ["231", "232", "233", "234", "235", "236", "237", "238"],
        "filament_flow_ratio": ["0.95", "0.96", "0.97", "0.98", "0.99", "1.00", "1.01", "1.02"],
        "filament_max_volumetric_speed": ["12", "18", "13", "19", "14", "20", "15", "21"],
        "filament_retraction_length": ["0.4", "0.9", "0.5", "1.0", "0.6", "1.1", "0.7", "1.2"],
        "filament_retraction_speed": ["25", "35", "26", "36", "27", "37", "28", "38"],
        "filament_z_hop": ["nil", "0.5", "0.3", "nil", "0.4", "0.6", "nil", "0.7"],
        "filament_wipe_distance": ["1.0", "2.0", "1.2", "2.2", "1.4", "2.4", "1.6", "2.6"],
        "enable_pressure_advance": ["1", "1", "1", "1", "1", "1", "1", "1"],
        "pressure_advance": ["0.021", "0.022", "0.023", "0.024", "0.025", "0.026", "0.027", "0.028"],
        "fan_min_speed": ["31", "32", "33", "34", "35", "36", "37", "38"],
        "fan_max_speed": ["71", "72", "73", "74", "75", "76", "77", "78"],
        "additional_cooling_fan_speed": ["51", "52", "53", "54", "55", "56", "57", "58"],
        "retraction_length": ["1.1", "1.2", "1.3", "1.4", "1.5"],
        "z_hop": ["0.21", "0.22", "0.23", "0.24", "0.25"],
    });
    settings
        .as_object_mut()
        .unwrap()
        .extend(updates.as_object().unwrap().clone());
    settings
}

/// A filament moves between Standard and High Flow, so Native expands the
/// filament columns to five entries and updates the template temperatures and
/// pressure advance commands when it moves.
fn assert_expanded_filament_moves(native: &str, self_index: &str, pa_commands: [&str; 2]) {
    assert!(native.contains(&format!("; filament_self_index = {self_index}\n")));
    assert!(values(native, "BLC", "nt").len() > 1);
    for pa in pa_commands {
        assert!(native.contains(pa));
    }
}

#[test]
fn h2c_layered_filament_settings_follow_the_moved_nozzle_type() {
    let project = cubes(filament_columns(json!({})), SHORT_LAST_TWO);
    let native = compare_layered("h2c-layered-filament-columns-", &project);
    assert_expanded_filament_moves(&native, "1,2,2,3,4", ["M900 K0.023 ", "M900 K0.024 "]);
}

#[test]
fn h2d_layered_filament_settings_on_a_tower_follow_the_moved_nozzle_type() {
    let updates = filament_columns(json!({
        "printer_model": "Bambu Lab H2D",
        "extruder_max_nozzle_count": ["1", "1"],
        "enable_prime_tower": "1",
        "enable_tower_interface_features": "1",
        "filament_adhesiveness_category": ["0", "100", "0", "0"],
    }));
    let project = cubes(updates, SHORT_LAST_TWO);
    let native = compare_layered("h2d-layered-tower-filament-columns-", &project);
    // 2.5.5 Print.cpp:4813-4818 expands the variant columns to six entries;
    // GCodeWriter.cpp:606 emits these pressure-advance values.
    assert_expanded_filament_moves(&native, "1,2,2,3,4,4", ["M900 K0.022 ", "M900 K0.024 "]);
}

/// The layer ids start again with each object while the stitched plan expands
/// the print-wide filament columns once (`Print.cpp:3802`).
#[test]
fn h2c_layered_filament_settings_of_each_object_match_native() {
    let updates = filament_columns(json!({ "print_sequence": "by object" }));
    let native = compare_layered(
        "h2c-layered-filament-columns-by-object-",
        &sequential_objects(updates),
    );
    assert!(native.contains("; filament_self_index = 1,2,2,3,4\n"));
    assert!(values(&native, "BLC", "fm").len() > 1);
}

#[test]
fn h2d_layered_variant_fan_columns_match_native() {
    let updates = filament_columns(json!({
        "printer_model": "Bambu Lab H2D",
        "extruder_max_nozzle_count": ["1", "1"],
        "enable_prime_tower": "1",
        "enable_tower_interface_features": "1",
        "filament_adhesiveness_category": ["0", "100", "0", "0"],
        "additional_cooling_fan_speed": ["11", "12", "13", "14", "15", "16", "17", "18"],
        "machine_start_gcode": "G28\n;FAN_A {max_additional_fan}",
        "before_layer_change_gcode": ";FAN_C {max_additional_fan}\nG92 E0",
        "layer_change_gcode": ";FAN_B {layer_num} {max_additional_fan}",
        "machine_end_gcode": ";FAN_D {max_additional_fan}",
    }));
    let project = cubes(updates, SHORT_LAST_TWO);
    let native = compare_layered("h2d-layered-variant-fan-", &project);
    assert!(native.contains(";FAN_A "), "Native fan probe missing");
    assert!(native.contains(";FAN_B "), "Native layer fan probe missing");
    assert!(
        native.contains(";FAN_C "),
        "Native before-layer fan probe missing"
    );
    assert!(native.contains(";FAN_D "), "Native end fan probe missing");
}
