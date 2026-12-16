use serde_json::Value;

use super::resaved;

const PLATE: &str = "Metadata/plate_1.json";

pub(super) fn compare_tower_member(native: &[u8], ares: &[u8], fixture: &str) {
    let expected: Value = serde_json::from_slice(native).unwrap();
    let actual: Value = serde_json::from_slice(ares).unwrap();
    let objects = expected["bbox_objects"].as_array().unwrap();
    let exported = actual["bbox_objects"].as_array().unwrap();
    let tower = objects.last().unwrap();
    assert_eq!(tower["name"], "wipe_tower");
    assert_eq!(objects.len(), exported.len(), "tower entry in {fixture}");
    let last = exported.last().unwrap();
    for key in ["name", "id", "bbox"] {
        assert_eq!(tower[key], last[key], "tower {key} in {fixture}");
    }
    assert_eq!(expected["bbox_all"], actual["bbox_all"], "{fixture}");
}

fn compare_tower(fixture: &str) {
    resaved::compare(fixture, "1", &[], PLATE, |native, ares| {
        compare_tower_member(native, ares, fixture);
    });
}

#[test]
fn type_one_tower_follows_the_print_objects() {
    compare_tower("bbl-type1-tower/h2c-0.6-two-heads.3mf");
}

#[test]
fn sequential_plate_bounds_include_the_tower() {
    compare_tower("by-object-filament-header/mixed-parts-by-object-tower.3mf");
}

#[test]
fn rotated_tower_preserves_the_order_of_opposite_corners() {
    compare_tower("timelapse-photo-head-count/left-tall-on-marker.3mf");
}

#[test]
fn reversed_tower_corners_leave_the_plate_bounds_unchanged() {
    compare_tower("timelapse-type2-tower-keepout/mytoolchanger-away.3mf");
}

#[test]
fn tower_free_plate_keeps_the_complete_member() {
    resaved::compare(
        "adaptive-cubic-bodies/k1-adaptive.3mf",
        "1",
        &[],
        PLATE,
        |native, ares| assert_eq!(native, ares),
    );
}
