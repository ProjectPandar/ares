use ares_core::{ConfigOverrides, GenerationMetadata};
use serde_json::json;

use super::{FOUR_PLA_PROJECT, NativeCase, OrcaRunner, maps};

#[test]
fn h2c_auto_flush_four_pla_dynamic_map_matches_native() {
    let runner = OrcaRunner::from_env()
        .unwrap()
        .expect("Native harness required");
    let overrides =
        ConfigOverrides::from_cli_json(br#"{"enable_filament_dynamic_map":"1"}"#).unwrap();
    let update = json!({
        "compatible_process_expression_group": vec![""; 4],
        "pellet_flow_coefficient": vec!["0.4157"; 4],
    });
    let project =
        super::super::input::settings_variant(FOUR_PLA_PROJECT, update.as_object().unwrap());
    let native = NativeCase::slice_live_with_override(
        &runner,
        &project,
        "h2c-auto-flush-four-pla-dynamic-",
        &["--enable-filament-dynamic-map=1"],
        overrides,
    );
    assert!(
        native
            .native
            .lines()
            .any(|line| line == "; enable_filament_dynamic_map = 1")
    );
    assert_eq!(maps(&native.native), ["2,2,2,1", "0,0,0,0", "3,2,1,0"]);
    native.compare(GenerationMetadata::deterministic(2026, 11, 10, 2, 0, 0));
}
