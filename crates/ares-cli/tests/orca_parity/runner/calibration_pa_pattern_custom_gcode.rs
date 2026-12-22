use ares_core::GenerationMetadata;

use super::{OrcaRunner, native_api_cli::NativeCase};

const PA_PATTERN: &[u8] =
    include_bytes!("../../../../../tests/parity/calibration-pa-pattern/pa_pattern.3mf");

#[test]
fn calibration_pa_pattern_custom_gcode_matches_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let case = NativeCase::slice(&runner, PA_PATTERN, "calibration-pa-pattern-");
    assert_eq!(case.native.matches("; CUSTOM_GCODE").count(), 4);
    assert_eq!(case.native.matches("M900 ").count(), 71);
    case.compare(GenerationMetadata::deterministic(2026, 8, 27, 0, 0, 0));
}
