use super::resaved;

fn compare(fixture: &str, check: impl FnOnce(&[u8], &[u8])) {
    resaved::compare(fixture, "1", &[], "Metadata/plate_1.json", check);
}

fn plate(native: &[u8], ares: &[u8]) {
    assert_eq!(
        std::str::from_utf8(native).unwrap(),
        std::str::from_utf8(ares).unwrap()
    );
}

fn first_tool(native: &[u8], ares: &[u8]) {
    let tool = |bytes: &[u8]| {
        let plate: serde_json::Value = serde_json::from_slice(bytes).unwrap();
        plate["first_extruder"].as_i64().unwrap()
    };
    assert_eq!(tool(native), tool(ares));
}

#[test]
fn two_used_extruders_start_with_the_scheduled_tool() {
    compare(
        "j1-used-extruder-follows-emitted-tools/both-used.3mf",
        plate,
    );
}

#[test]
fn mixed_filament_starts_with_the_third_component() {
    compare("mixed-filament-runtime/three-components-split.3mf", plate);
}

#[test]
fn sequential_printing_with_a_tower_keeps_the_plate_tool() {
    compare(
        "by-object-filament-header/mixed-parts-by-object-tower.3mf",
        first_tool,
    );
}

#[test]
fn rotated_tower_starts_with_the_primed_tool() {
    compare(
        "timelapse-photo-head-count/left-tall-on-marker.3mf",
        first_tool,
    );
}

#[test]
fn single_tool_plate_keeps_its_initial_extruder() {
    compare("adaptive-cubic-bodies/k1-adaptive.3mf", plate);
}
