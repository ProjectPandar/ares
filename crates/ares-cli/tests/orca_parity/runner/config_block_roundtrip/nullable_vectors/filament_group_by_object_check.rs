//! Print.cpp:3705-3744 by-object multi-object skips the after-group printable check.
use super::super::super::native_api_cli::NativeCase;
use crate::OrcaRunner;
use ares_core::GenerationMetadata;
use serde_json::json;

const PROJECT: &[u8] = include_bytes!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../tests/parity/filament-group-flush-context/x2d_pla_short_middle_high_load_time.3mf"
));

fn compare(name: &str, printable: &[&str]) {
    let runner = OrcaRunner::from_env()
        .unwrap()
        .expect("Native harness required");
    let update = json!({
        "print_sequence": "by object",
        "other_layers_print_sequence": ["2", "4", "3", "2", "1"],
        "filament_printable": printable,
        "prime_tower_skip_points": "0",
    });
    let project = super::input::settings_variant(PROJECT, update.as_object().unwrap());
    let case = NativeCase::slice_live(&runner, &project, &format!("by-object-check-{name}-"));
    case.compare(GenerationMetadata::deterministic(2026, 12, 29, 0, 0, 0));
}

#[test]
fn by_object_multi_object_skips_after_group_printable_check() {
    compare("not-printable-right", &["0", "2", "2"]);
    compare("printable-right", &["3", "2", "2"]);
    compare("printable-left", &["1", "2", "2"]);
}
