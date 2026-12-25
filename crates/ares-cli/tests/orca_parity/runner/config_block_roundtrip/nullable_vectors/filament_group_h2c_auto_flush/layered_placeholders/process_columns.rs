use super::{SHORT_LAST_TWO, compare_layered, compare_static, cubes, sequential_objects};
use serde_json::{Value, json};

/// The project saves three nozzle types for the left head and two for the
/// right one. Every process column gets its own value.
fn process_columns(updates: Value) -> Value {
    let columns = |first: u32, step: u32| {
        (0..5)
            .map(|index| (first + step * index).to_string())
            .collect::<Vec<_>>()
    };
    let mut settings = json!({
        "initial_layer_speed": columns(41, 3),
        "initial_layer_infill_speed": columns(61, 4),
        "outer_wall_speed": columns(60, 20),
        "inner_wall_speed": columns(70, 21),
        "sparse_infill_speed": columns(80, 22),
        "internal_solid_infill_speed": columns(75, 23),
        "top_surface_speed": columns(65, 17),
        "gap_infill_speed": columns(35, 5),
        "bridge_speed": columns(25, 4),
        "travel_speed": columns(300, 40),
        "default_acceleration": columns(4000, 500),
        "initial_layer_acceleration": columns(400, 50),
        "outer_wall_acceleration": columns(2000, 300),
        "inner_wall_acceleration": columns(3000, 310),
        "top_surface_acceleration": columns(1500, 320),
        "travel_acceleration": columns(6000, 700),
        "top_solid_infill_flow_ratio": ["1", "0.98", "0.96", "0.94", "0.92"],
    });
    settings
        .as_object_mut()
        .unwrap()
        .extend(updates.as_object().unwrap().clone());
    settings
}

/// The second filament prints on both heads.
fn assert_second_filament_moves(native: &str) {
    let mut nozzles = native
        .lines()
        .filter(|line| line.starts_with("; @RC ") && line.contains(" cf=1 "))
        .map(|line| line.split(" noz=").nth(1).unwrap().split(' ').next())
        .collect::<Vec<_>>();
    nozzles.sort_unstable();
    nozzles.dedup();
    assert_eq!(nozzles.len(), 2);
}

#[test]
fn h2c_layered_process_settings_follow_the_moved_head() {
    let project = cubes(process_columns(json!({})), SHORT_LAST_TWO);
    let native = compare_layered("h2c-layered-process-columns-", &project);
    assert_second_filament_moves(&native);
}

#[test]
fn h2d_layered_process_settings_on_a_tower_follow_the_moved_head() {
    let updates = process_columns(json!({
        "printer_model": "Bambu Lab H2D",
        "extruder_max_nozzle_count": ["1", "1"],
        "enable_prime_tower": "1",
    }));
    let project = cubes(updates, SHORT_LAST_TWO);
    let native = compare_layered("h2d-layered-tower-process-columns-", &project);
    assert_second_filament_moves(&native);
}

/// The layer ids start again with each object.
#[test]
fn h2c_layered_process_settings_of_each_object_match_native() {
    let updates = process_columns(json!({ "print_sequence": "by object" }));
    let native = compare_layered(
        "h2c-layered-process-columns-by-object-",
        &sequential_objects(updates),
    );
    assert_second_filament_moves(&native);
}

#[test]
fn h2d_travel_speed_follows_each_filament_change() {
    let updates = process_columns(json!({
        "printer_model": "Bambu Lab H2D",
        "extruder_max_nozzle_count": ["1", "1"],
    }));
    let native = compare_static("h2d-travel-columns-", &cubes(updates, [1.0, 1.0, 1.0, 1.0]));
    for speed in ["F18000", "F25200"] {
        assert!(native.lines().any(|line| line.ends_with(speed)));
    }
}

#[test]
fn h2c_layered_head_geometry_follows_the_moved_head() {
    let updates = json!({
        "extruder_offset": ["0x0", "1.5x0.7"],
        "travel_slope": ["3", "8"],
    });
    let project = cubes(updates, SHORT_LAST_TWO);
    let native = compare_layered("h2c-layered-head-geometry-", &project);
    assert_second_filament_moves(&native);
}
