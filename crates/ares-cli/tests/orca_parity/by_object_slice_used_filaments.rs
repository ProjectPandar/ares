#![cfg(target_os = "linux")]
use ares_core::{ConfigOverrides, GenerationMetadata};
use serde_json::json;

use crate::runner::{OrcaRunner, native_api_cli::NativeCase, repo_root};

const X1C_CUSTOM_TOOL_CHANGE: &str = "session-tool-change-remap-once/x1c-cube-tool-change-to-3.3mf";

#[test]
fn by_object_header_ignores_custom_tool_change_filament() {
    let case = slice_x1c(
        "by-object-header-custom-tool-change-",
        &["--print-sequence", "by object"],
        json!({"print_sequence": "by object"}),
    );
    assert_line(&case.native, "; filament: 1");
    case.compare(GenerationMetadata::deterministic(2026, 12, 27, 2, 0, 0));
}

#[test]
fn by_layer_header_keeps_custom_tool_change_filament() {
    let case = slice_x1c("by-layer-header-custom-tool-change-", &[], json!({}));
    assert_line(&case.native, "; filament: 1,3");
    case.compare(GenerationMetadata::deterministic(2026, 12, 27, 2, 0, 0));
}

#[test]
fn by_layer_first_layer_placeholders_ignore_unused_tpu_filament() {
    let end = "; PH tpu={has_tpu_in_first_layer} bbl={is_all_bbl_filament} used={is_extruder_used[0]},{is_extruder_used[1]},{is_extruder_used[2]}";
    let option = format!("--machine-end-gcode={end}");
    let case = slice_x1c(
        "by-layer-first-layer-tpu-placeholder-",
        &["--filament-type=PLA;PLA;TPU", &option],
        json!({
            "filament_type": ["PLA", "PLA", "TPU"],
            "machine_end_gcode": end,
        }),
    );
    assert_line(&case.native, "; PH tpu=false bbl=true used=true,false,true");
    case.compare(GenerationMetadata::deterministic(2026, 12, 27, 2, 0, 0));
}

#[test]
fn by_object_first_layer_placeholders_ignore_unused_tpu_filament() {
    let end = "; PH tpu={has_tpu_in_first_layer} bbl={is_all_bbl_filament} used={is_extruder_used[0]},{is_extruder_used[1]},{is_extruder_used[2]}";
    let option = format!("--machine-end-gcode={end}");
    let case = slice_x1c(
        "by-object-first-layer-tpu-placeholder-",
        &[
            "--print-sequence",
            "by object",
            "--filament-type=PLA;PLA;TPU",
            &option,
        ],
        json!({
            "print_sequence": "by object",
            "filament_type": ["PLA", "PLA", "TPU"],
            "machine_end_gcode": end,
        }),
    );
    assert_line(
        &case.native,
        "; PH tpu=false bbl=true used=true,false,false",
    );
    case.compare(GenerationMetadata::deterministic(2026, 12, 27, 2, 0, 0));
}

#[test]
fn by_object_flush_into_objects_uses_per_object_dontcare_filaments() {
    for (label, fixture) in [
        (
            "fan-mover",
            "sequential-fan-mover/small-seq-default-off.3mf",
        ),
        ("template", "start-template-filament/object-legacy.3mf"),
    ] {
        let case = slice_fixture(
            &format!("by-object-flush-into-objects-{label}-"),
            fixture,
            &["--flush-into-objects=1"],
            json!({"flush_into_objects": "1"}),
        );
        assert_line(&case.native, "; filament: 1,2");
        assert_line(&case.native, "; filament_map = 1,2");
        case.compare(GenerationMetadata::deterministic(2026, 12, 27, 2, 0, 0));
    }
}

fn slice_x1c(prefix: &str, options: &[&str], overrides: serde_json::Value) -> NativeCase {
    slice_fixture(prefix, X1C_CUSTOM_TOOL_CHANGE, options, overrides)
}

fn slice_fixture(
    prefix: &str,
    fixture: &str,
    options: &[&str],
    overrides: serde_json::Value,
) -> NativeCase {
    let runner = OrcaRunner::from_env()
        .unwrap()
        .expect("Native harness required");
    let project = std::fs::read(repo_root().join("tests/parity").join(fixture)).unwrap();
    let overrides =
        ConfigOverrides::from_cli_json(&serde_json::to_vec(&overrides).unwrap()).unwrap();
    NativeCase::slice_live_with_override(&runner, &project, prefix, options, overrides)
}

fn assert_line(text: &str, expected: &str) {
    assert!(
        text.lines().any(|line| line == expected),
        "missing {expected:?}"
    );
}
