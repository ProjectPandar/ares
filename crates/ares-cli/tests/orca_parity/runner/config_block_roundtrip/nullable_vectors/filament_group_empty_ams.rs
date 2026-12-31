//! PrintConfig.cpp:869-888 empty `extruder_ams_count` entries.
use super::super::super::native_api_cli::NativeCase;
use crate::OrcaRunner;
use ares_core::{ConfigOverrides, GenerationMetadata};
use serde_json::json;

const PROJECT: &[u8] = include_bytes!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../tests/parity/filament-group-flush-mechanisms/h2c_manual_multi_nozzle_two_filaments.3mf"
));

fn metadata() -> GenerationMetadata {
    GenerationMetadata::deterministic(2026, 12, 29, 0, 0, 0)
}

fn compare_file(name: &str, ams: &[&str], mode: &str) {
    let runner = OrcaRunner::from_env()
        .unwrap()
        .expect("Native harness required");
    let update = json!({
        "extruder_ams_count": ams,
        "filament_map_mode": mode,
        "prime_tower_skip_points": "0",
    });
    let project = super::input::settings_variant(PROJECT, update.as_object().unwrap());
    let case = NativeCase::slice_live(&runner, &project, &format!("empty-ams-{name}-"));
    case.compare(metadata());
}

#[test]
fn empty_extruder_ams_entries_match_native() {
    for (name, ams) in [
        ("both", &["", ""][..]),
        ("second", &["1#0", ""][..]),
        ("one", &[""][..]),
    ] {
        compare_file(&format!("manual-{name}"), ams, "Manual");
    }
    for mode in ["Auto For Flush", "Auto For Match"] {
        compare_file(&format!("auto-{}", mode.replace(' ', "-")), &["", ""], mode);
    }
}

#[test]
fn empty_extruder_ams_cli_option_matches_native() {
    let runner = OrcaRunner::from_env()
        .unwrap()
        .expect("Native harness required");
    let overrides = ConfigOverrides::from_cli_json(
        br#"{"extruder_ams_count":["",""],"prime_tower_skip_points":"0"}"#,
    )
    .unwrap();
    let case = NativeCase::slice_live_with_override(
        &runner,
        PROJECT,
        "empty-ams-cli-",
        &["--extruder-ams-count=;", "--prime-tower-skip-points=0"],
        overrides,
    );
    case.compare(metadata());
}
