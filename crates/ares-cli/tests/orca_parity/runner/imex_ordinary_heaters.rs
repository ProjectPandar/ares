use serde_json::{Value, json};

use super::{native_api_cli::NativeCase, profile_entry::plater_archive::rewrite_archive};
use crate::OrcaRunner;

#[path = "imex_ordinary_heaters/same_heater_standby.rs"]
mod same_heater_standby;
#[path = "imex_ordinary_heaters/shared_heater_last_use.rs"]
mod shared_heater_last_use;

const PROJECT: &[u8] = include_bytes!(
    "../../../../../tests/parity/imex-plate-routing/idex-primary-two-colours-standard.3mf"
);

fn assert_primary_heater_addresses(map: [&str; 2], expected: [&str; 2]) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let input = rewrite_archive(PROJECT, |name, text| {
        if name != "Metadata/project_settings.config" {
            return None;
        }
        let mut settings: Value = serde_json::from_str(text).unwrap();
        settings["physical_extruder_map"] = json!(map);
        Some(settings.to_string())
    });
    let case = NativeCase::slice_live(
        &runner,
        &input,
        &format!("idex-ordinary-heaters-{}-", map[0]),
    );
    let (api, cli) = case.compare(ares_core::GenerationMetadata::default());
    for output in [case.native.as_bytes(), &api, &cli] {
        let layer_two = std::str::from_utf8(output)
            .unwrap()
            .split(";LAYER_CHANGE")
            .nth(2)
            .unwrap();
        let temperatures: Vec<_> = layer_two
            .lines()
            .filter_map(|line| line.strip_suffix(" ; set nozzle temperature"))
            .collect();
        assert_eq!(temperatures, expected);
    }
}

#[test]
fn idex_primary_addressed_heaters_follow_the_identity_map() {
    assert_primary_heater_addresses(["0", "1"], ["M104 S198 T0", "M104 S213 T1"]);
}

#[test]
fn idex_primary_addressed_heaters_follow_the_swapped_map() {
    assert_primary_heater_addresses(["1", "0"], ["M104 S198 T1", "M104 S213 T0"]);
}
