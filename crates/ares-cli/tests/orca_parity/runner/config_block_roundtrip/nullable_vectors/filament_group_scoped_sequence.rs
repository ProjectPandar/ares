//! ToolOrdering.cpp:2940-2998 object-scoped `other_layers_print_sequence`.
use super::super::super::native_api_cli::NativeCase;
use crate::OrcaRunner;
use ares_core::{ConfigOverrides, GenerationMetadata};
use serde_json::json;

const PROJECT: &[u8] = include_bytes!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../tests/parity/filament-group-flush-mechanisms/x2d_pla_other_layers_ascending_custom_order.3mf"
));

fn metadata() -> GenerationMetadata {
    GenerationMetadata::deterministic(2026, 12, 29, 0, 0, 0)
}

fn project() -> Vec<u8> {
    let update = json!({
        "print_sequence": "by object",
        "outer_wall_filament_id": "3",
        "prime_tower_skip_points": "0",
    });
    super::input::settings_variant(PROJECT, update.as_object().unwrap())
}

#[test]
fn by_object_scoped_ordering_applies_other_layers_print_sequence() {
    let runner = OrcaRunner::from_env()
        .unwrap()
        .expect("Native harness required");
    let active = NativeCase::slice_live(&runner, &project(), "by-object-scoped-seq-");
    assert!(active.native.contains("M620 S0A B H-1") && active.native.contains("M620 S2A B H-1"));
    active.compare(metadata());
}

#[test]
fn by_object_scoped_ordering_sequence_off_control() {
    let runner = OrcaRunner::from_env()
        .unwrap()
        .expect("Native harness required");
    let overrides =
        ConfigOverrides::from_cli_json(br#"{"other_layers_print_sequence_nums":"0"}"#).unwrap();
    let off = NativeCase::slice_live_with_override(
        &runner,
        &project(),
        "by-object-scoped-seq-off-",
        &["--other-layers-print-sequence-nums=0"],
        overrides,
    );
    off.compare(metadata());
}

#[test]
fn seeded_by_object_first_layer_applies_print_sequence_range() {
    let runner = OrcaRunner::from_env()
        .unwrap()
        .expect("Native harness required");
    let update = json!({
        "filament_map_mode": "Manual",
        "print_sequence": "by object",
        "outer_wall_filament_id": "1",
        "support_filament": "1",
        "support_interface_filament": "3",
        "first_layer_print_sequence": ["1", "3", "2"],
        "other_layers_print_sequence": ["1", "5", "3", "2", "1"],
        "other_layers_print_sequence_nums": "1",
        "prime_tower_skip_points": "0",
    });
    let project = super::input::settings_variant(PROJECT, update.as_object().unwrap());
    let case = NativeCase::slice_live(&runner, &project, "by-object-seeded-seq-");
    case.compare(metadata());
}
