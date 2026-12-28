use super::{SHORT_LAST_TWO, compare_layered, cubes, sequential_objects, values};
use serde_json::{Value, json};

fn generic_two_heads(updates: Value) -> Value {
    let mut settings = json!({
        "printer_model": "Generic Two Head",
        "extruder_max_nozzle_count": ["1", "1"],
    });
    settings
        .as_object_mut()
        .unwrap()
        .extend(updates.as_object().unwrap().clone());
    settings
}

#[test]
fn generic_two_heads_layered_order_matches_native() {
    let project = cubes(generic_two_heads(json!({})), SHORT_LAST_TWO);
    let native = compare_layered("generic-two-heads-layered-order-", &project);
    assert!(values(&native, "CF", "old").len() > 2);
}

#[test]
fn generic_two_heads_layered_tower_order_matches_native() {
    let updates = generic_two_heads(json!({
        "enable_prime_tower": "1",
        "single_extruder_multi_material": "0",
    }));
    let project = cubes(updates, SHORT_LAST_TWO);
    let native = compare_layered("generic-two-heads-layered-tower-order-", &project);
    assert!(values(&native, "CF", "old").len() > 2);
}

#[test]
fn generic_two_heads_layered_by_object_order_matches_native() {
    let updates = generic_two_heads(json!({
        "print_sequence": "by object",
        "single_extruder_multi_material": "0",
    }));
    let project = sequential_objects(updates);
    let native = compare_layered("generic-two-heads-layered-by-object-", &project);
    assert_eq!(values(&native, "FILE", "ff"), ["1,0"]);
    assert_eq!(values(&native, "FILE", "fnm"), ["0,1,0,0"]);
}
