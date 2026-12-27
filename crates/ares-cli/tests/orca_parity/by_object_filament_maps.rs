use ares_core::{ConfigOverrides, GenerationMetadata};
use serde_json::json;

use crate::runner::{OrcaRunner, native_api_cli::NativeCase, repo_root};

const H2C_MANUAL_MULTI_NOZZLE: &str = "filament-group-flush-mechanisms/h2c_manual_multi_nozzle.3mf";
const H2C_MANUAL_TWO_FILAMENTS: &str =
    "filament-group-flush-mechanisms/h2c_manual_multi_nozzle_two_filaments.3mf";
const H2C_INVENTORY_CONTEXTS: &str = "nozzle-id-diameters/h2c-inventory-contexts.3mf";
const H2C_NOZZLE_CARRYOVER: &str = "h2c-nozzle-carryover/nonzero-load-unload.3mf";
const H2C_SINGLE_OBJECT: &str = "h2c-manual-hybrid/mixed-standard.3mf";

#[test]
fn by_object_manual_multi_nozzle_keeps_saved_nozzle_map_in_config() {
    for (label, fixture) in [
        ("multi-nozzle", H2C_MANUAL_MULTI_NOZZLE),
        ("two-filaments", H2C_MANUAL_TWO_FILAMENTS),
        ("inventory-contexts", H2C_INVENTORY_CONTEXTS),
        ("nozzle-carryover", H2C_NOZZLE_CARRYOVER),
    ] {
        compare_by_object(label, fixture, "1");
    }
}

#[test]
fn by_layer_manual_multi_nozzle_still_writes_derived_nozzle_map() {
    let runner = OrcaRunner::from_env()
        .unwrap()
        .expect("Native harness required");
    let project = load(H2C_MANUAL_MULTI_NOZZLE);
    let case = NativeCase::slice_live(&runner, &project, "by-layer-manual-nozzle-map-");
    assert_line(&case.native, "; filament_nozzle_map = 0,1,0");
    case.compare(GenerationMetadata::deterministic(2026, 12, 27, 1, 0, 0));
}

#[test]
fn by_object_single_object_manual_keeps_per_object_map_writeback() {
    compare_by_object("single-object", H2C_SINGLE_OBJECT, "1");
}

#[test]
fn by_object_manual_custom_gcode_placeholders_match_grouping_and_saved_maps() {
    let runner = OrcaRunner::from_env()
        .unwrap()
        .expect("Native harness required");
    let project = load(H2C_MANUAL_MULTI_NOZZLE);
    let gcode = "; LC nz={filament_nozzle_map[0]},{filament_nozzle_map[1]},{filament_nozzle_map[2]} cur={current_nozzle_id} first={initial_nozzle_id} nd={nozzle_diameter_at_nozzle_id[0]},{nozzle_diameter_at_nozzle_id[1]}";
    let overrides = ConfigOverrides::from_cli_json(
        &serde_json::to_vec(&json!({
            "print_sequence": "by object",
            "layer_change_gcode": gcode,
        }))
        .unwrap(),
    )
    .unwrap();
    let case = NativeCase::slice_live_with_override(
        &runner,
        &project,
        "by-object-manual-placeholder-maps-",
        &[
            "--print-sequence",
            "by object",
            "--layer-change-gcode",
            gcode,
        ],
        overrides,
    );
    for expected in [
        "; LC nz=1,1,1 cur=0 first=0 nd=0.4,0.4",
        "; LC nz=1,1,1 cur=1 first=0 nd=0.4,0.4",
    ] {
        assert_line(&case.native, expected);
    }
    case.compare(GenerationMetadata::deterministic(2026, 12, 27, 1, 0, 0));
}

fn compare_by_object(label: &str, fixture: &str, expected_nozzle_map: &str) {
    let runner = OrcaRunner::from_env()
        .unwrap()
        .expect("Native harness required");
    let project = load(fixture);
    let overrides = ConfigOverrides::from_cli_json(br#"{"print_sequence":"by object"}"#).unwrap();
    let case = NativeCase::slice_live_with_override(
        &runner,
        &project,
        &format!("by-object-manual-map-{label}-"),
        &["--print-sequence", "by object"],
        overrides,
    );
    assert_line(
        &case.native,
        &format!("; filament_nozzle_map = {expected_nozzle_map}"),
    );
    case.compare(GenerationMetadata::deterministic(2026, 12, 27, 1, 0, 0));
}

fn load(fixture: &str) -> Vec<u8> {
    std::fs::read(repo_root().join("tests/parity").join(fixture)).unwrap()
}

fn assert_line(text: &str, expected: &str) {
    assert!(
        text.lines().any(|line| line == expected),
        "missing {expected:?}"
    );
}
