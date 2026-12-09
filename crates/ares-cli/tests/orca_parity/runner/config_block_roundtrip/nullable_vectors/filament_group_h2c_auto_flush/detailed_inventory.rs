use serde_json::json;

use super::super::input::settings_variant;
use super::{FOUR_PLA_PROJECT, NativeCase, OrcaRunner, PROJECT, maps};

const TPU_PROJECT: &[u8] = include_bytes!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../tests/parity/filament-group-flush-mechanisms/h2c_auto_flush_tpu_and_two_pla.3mf"
));

#[test]
fn detailed_inventory_seeded_six_matches_native() {
    compare_detailed_inventory(PROJECT, 6, ["2", "0", "1"]);
}

#[test]
fn detailed_inventory_left_zero_matches_native() {
    compare_detailed_inventory_counts(PROJECT, [0, 6], ["2", "0", "1"]);
}

#[test]
fn detailed_inventory_right_zero_matches_native() {
    compare_detailed_inventory_counts(PROJECT, [1, 0], ["1", "0", "0"]);
}

#[test]
fn detailed_inventory_sole_right_nozzle_is_dense() {
    compare_detailed_inventory_counts(PROJECT, [0, 1], ["2", "0", "0"]);
}

#[test]
fn detailed_inventory_right_three_matches_native() {
    compare_detailed_inventory(PROJECT, 3, ["2", "0", "1"]);
}

#[test]
fn detailed_inventory_four_pla_right_one_matches_native() {
    compare_detailed_inventory(FOUR_PLA_PROJECT, 1, ["2,2,2,1", "0,0,0,0", "1,1,1,0"]);
}

#[test]
fn detailed_inventory_tpu_right_one_matches_native() {
    compare_detailed_inventory(TPU_PROJECT, 1, ["2,2,1", "0,0,0", "1,1,0"]);
}

#[test]
fn detailed_inventory_tpu_seeded_six_matches_native() {
    compare_detailed_inventory(TPU_PROJECT, 6, ["2,2,1", "0,0,0", "2,1,0"]);
}

#[test]
fn detailed_inventory_tpu_left_zero_matches_native() {
    compare_detailed_inventory_counts(TPU_PROJECT, [0, 6], ["2,2,2", "0,0,0", "2,1,0"]);
}

fn compare_detailed_inventory(source: &[u8], right_count: u8, expected_maps: [&str; 3]) {
    compare_detailed_inventory_counts(source, [1, right_count], expected_maps);
}

fn compare_detailed_inventory_counts(source: &[u8], counts: [u8; 2], expected_maps: [&str; 3]) {
    let runner = OrcaRunner::from_env()
        .unwrap()
        .expect("Native harness required");
    let stats = counts.map(|count| format!("Standard#{count}"));
    let project = settings_variant(
        source,
        json!({"extruder_nozzle_stats": stats}).as_object().unwrap(),
    );
    let prefix = format!(
        "h2c-auto-detailed-inventory-left-{}-right-{}-",
        counts[0], counts[1]
    );
    let native = NativeCase::slice_live(&runner, &project, &prefix);
    assert!(
        native
            .native
            .contains("\n; extruder_max_nozzle_count = 1,6\n")
    );
    assert!(native.native.contains(&format!(
        "\n; extruder_nozzle_stats = Standard#{};Standard#{}\n",
        counts[0], counts[1]
    )));
    assert_eq!(maps(&native.native), expected_maps);
    native.compare(ares_core::GenerationMetadata::default());
}
