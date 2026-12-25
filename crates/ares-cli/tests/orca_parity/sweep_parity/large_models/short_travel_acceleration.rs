use serde_json::json;

use super::{Preset, compare_changed_presets};
use crate::runner::OrcaRunner;

const VORON: (&str, &str) = ("Voron", "Voron 2.4 350 0.4 nozzle");

#[test]
fn short_travel_to_external_wall_is_measured_between_scaled_points() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    compare_changed_presets(
        &runner,
        "short-travel-external",
        VORON,
        &[(
            Preset::Filament,
            "filament_retraction_minimum_travel",
            json!(["0.6391"]),
        )],
        "extruder_idler.obj",
    );
}

#[test]
fn short_travel_to_overhang_wall_is_measured_between_scaled_points() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    compare_changed_presets(
        &runner,
        "short-travel-overhang",
        VORON,
        &[
            (
                Preset::Filament,
                "filament_retraction_minimum_travel",
                json!(["0.9173"]),
            ),
            (
                Preset::Process,
                "initial_layer_travel_acceleration",
                json!("6000"),
            ),
            (Preset::Process, "initial_layer_travel_jerk", json!("11")),
        ],
        "extruder_idler.obj",
    );
}

#[test]
fn short_travel_with_zero_outer_wall_acceleration_sets_none() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    compare_changed_presets(
        &runner,
        "short-travel-zero-outer",
        VORON,
        &[(Preset::Process, "outer_wall_acceleration", json!("0"))],
        "extruder_idler.obj",
    );
}

#[test]
fn short_travel_with_zero_bridge_acceleration_sets_none() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    compare_changed_presets(
        &runner,
        "short-travel-zero-bridge",
        VORON,
        &[(Preset::Process, "bridge_acceleration", json!("0"))],
        "extruder_idler.obj",
    );
}
