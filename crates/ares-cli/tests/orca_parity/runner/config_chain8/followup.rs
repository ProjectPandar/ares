use serde_json::{Value, json};

use super::super::OrcaRunner;
use super::support::{
    check_project_export_key, check_project_fixture, fixture_root, refuse_project,
};

const SLICE_0: &[&str] = &["--slice", "0", "--outputdir", "out"];
const TWO_REGION: &str = "tests/parity/interface-shells/two-region-prism.3mf";
const H2C: &str = "tests/parity/bbl-type1-tower/h2c-0.6-two-heads.3mf";

#[test]
fn interrupted_tower_and_self_index_match_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = fixture_root("interrupted-defaults");
    for (label, fixture, edit_key, value, key, route, expected) in [
        (
            "tower-x-3mf",
            "tests/parity/orca_cli_ender3.3mf",
            "activate_air_filtration",
            json!(["1", "nil", "", "0"]),
            "wipe_tower_x",
            vec!["--export-3mf", "out/x.3mf"],
            json!(["5"]),
        ),
        (
            "tower-y-settings",
            "tests/parity/orca_cli_ender3.3mf",
            "activate_air_filtration",
            json!(["1", "nil", "", "0"]),
            "wipe_tower_y",
            vec!["--export-settings", "out/s.json"],
            json!(["210"]),
        ),
        (
            "tower-two-region",
            TWO_REGION,
            "activate_air_filtration",
            json!(["2"]),
            "wipe_tower_x",
            vec!["--export-settings", "out/s.json"],
            json!(["44.0998"]),
        ),
        (
            "tower-h2c",
            H2C,
            "activate_air_filtration",
            json!(["maybe", "2", "", "true"]),
            "wipe_tower_y",
            vec!["--export-settings", "out/s.json"],
            json!(["121.447"]),
        ),
        (
            "self-index-h2c",
            H2C,
            "filament_retract_when_changing_layer",
            json!(["yes", "", " 1", "true"]),
            "filament_self_index",
            vec!["--export-settings", "out/s.json"],
            json!(["1"]),
        ),
    ] {
        check_project_export_key(
            &runner,
            &root,
            label,
            (fixture, &[(edit_key, value)]),
            (&route, key, Some(&expected)),
        );
    }
}

#[test]
fn refusal_runs_after_range_and_print_validation() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = fixture_root("refusal-order");
    check_project_fixture(
        &runner,
        &root,
        "range-check-wins",
        (
            "tests/parity/orca_cli_ender3.3mf",
            &[
                ("filament_soluble", json!(["2"])),
                ("fan_max_speed", json!(["-2"])),
            ],
        ),
        SLICE_0,
    );
    check_project_fixture(
        &runner,
        &root,
        "relative-extruder-validation-wins",
        (
            TWO_REGION,
            &[("activate_air_filtration", json!(["nil", "maybe"]))],
        ),
        SLICE_0,
    );
}

#[test]
fn two_region_empty_lists_match_native_or_refuse_only_crash_and_panic_keys() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = fixture_root("empty-list-table");
    for key in [
        "activate_air_filtration",
        "activate_air_filtration_during_print",
        "activate_air_filtration_on_completion",
        "adaptive_pressure_advance",
        "adaptive_pressure_advance_model",
        "additional_cooling_fan_speed",
        "complete_print_exhaust_fan_speed",
        "during_print_exhaust_fan_speed",
        "default_filament_profile",
        "extruder_colour",
        "filament_adaptive_volumetric_speed",
        "filament_extruder_variant",
        "filament_flush_temp",
        "filament_multitool_ramming",
        "filament_minimal_purge_on_wipe_tower",
        "filament_retract_when_changing_layer",
        "filament_wipe",
        "filament_z_hop_types",
        "long_retractions_when_cut",
        "long_retractions_when_ec",
        "nozzle_flush_dataset",
        "nozzle_type",
        "retract_lift_enforce",
        "retract_when_changing_layer",
        "volumetric_speed_coefficients",
        "wipe",
        "z_hop_types",
    ] {
        check_project_fixture(
            &runner,
            &root,
            &format!("match-{key}"),
            (TWO_REGION, &[(key, json!([]))]),
            SLICE_0,
        );
    }
    for key in [
        "adaptive_pressure_advance_overhangs",
        "print_extruder_id",
        "pressure_advance",
        "filament_multitool_ramming_flow",
        "filament_multitool_ramming_volume",
    ] {
        check_project_fixture(
            &runner,
            &root,
            &format!("match-{key}"),
            (TWO_REGION, &[(key, json!([]))]),
            SLICE_0,
        );
    }
    for key in [
        "dont_slow_down_outer_wall",
        "enable_pressure_advance",
        "extruder_offset",
        "filament_cooling_moves",
        "filament_end_gcode",
        "filament_is_support",
        "filament_ramming_parameters",
        "filament_soluble",
        "filament_start_gcode",
        "filament_tower_interface_print_temp",
        "nozzle_temperature_initial_layer",
        "slow_down_for_layer_cooling",
    ] {
        check_project_fixture(
            &runner,
            &root,
            &format!("match-{key}"),
            (TWO_REGION, &[(key, json!([]))]),
            SLICE_0,
        );
    }
    for key in [
        "extruder_type",
        "filament_self_index",
        "filament_type",
        "nozzle_temperature",
        "nozzle_temperature_range_high",
        "nozzle_temperature_range_low",
        "nozzle_volume_type",
    ] {
        refuse_project(
            &runner,
            &root,
            &format!("refuse-{key}"),
            (TWO_REGION, &[(key, json!([]))]),
            (
                SLICE_0,
                &format!("option {key} is empty after deserialization"),
            ),
        );
    }
    for key in ["nozzle_type", "print_extruder_id", "wipe"] {
        refuse_project(
            &runner,
            &root,
            &format!("refuse-two-categories-{key}"),
            (
                "tests/parity/bbl-type1-tower/two-categories.3mf",
                &[(key, json!([]))],
            ),
            (
                SLICE_0,
                &format!("option {key} is empty after deserialization"),
            ),
        );
    }
}

#[test]
fn empty_vector_read_conditions_match_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = fixture_root("empty-read-conditions");
    let ender3 = "tests/parity/orca_cli_ender3.3mf";
    let two_categories = "tests/parity/bbl-type1-tower/two-categories.3mf";
    for (label, fixture, edits) in [
        (
            "filament-retraction-length-zero",
            TWO_REGION,
            vec![("filament_retraction_length", json!([]))],
        ),
        (
            "retraction-length-zero",
            TWO_REGION,
            vec![("retraction_length", json!([]))],
        ),
        (
            "print-extruder-id",
            TWO_REGION,
            vec![("print_extruder_id", json!([]))],
        ),
        (
            "support-single-filament",
            ender3,
            vec![("filament_is_support", json!([]))],
        ),
        (
            "ramming-type1-tower",
            two_categories,
            vec![("filament_ramming_parameters", json!([]))],
        ),
        (
            "soluble-and-wipe-single-filament",
            ender3,
            vec![("filament_soluble", json!([])), ("wipe", json!([]))],
        ),
        (
            "adaptive-pa-overhangs-disabled",
            ender3,
            vec![("adaptive_pressure_advance_overhangs", json!([]))],
        ),
        (
            "cooling-moves-type1-tower",
            two_categories,
            vec![("filament_cooling_moves", json!([]))],
        ),
        (
            "toolchange-length-single-filament",
            ender3,
            vec![("retract_length_toolchange", json!([]))],
        ),
    ] {
        check_project_fixture(&runner, &root, label, (fixture, &edits), SLICE_0);
    }
    check_project_fixture(
        &runner,
        &root,
        "tower-interface-type1-no-flag",
        (
            two_categories,
            &[("filament_tower_interface_print_temp", json!([]))],
        ),
        SLICE_0,
    );
}

#[test]
fn missing_wipe_tower_defaults_match_native_slice_and_export_settings() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = fixture_root("missing-wipe-defaults");
    let removed = [("wipe_tower_x", Value::Null), ("wipe_tower_y", Value::Null)];
    check_project_fixture(&runner, &root, "slice", (TWO_REGION, &removed), SLICE_0);
    let settings_route = ["--export-settings", "out/s.json"];
    check_project_fixture(
        &runner,
        &root,
        "settings",
        (TWO_REGION, &removed),
        &settings_route,
    );
    for key in ["wipe_tower_x", "wipe_tower_y"] {
        check_project_export_key(
            &runner,
            &root,
            &format!("settings-{key}"),
            (TWO_REGION, &removed),
            (&settings_route, key, None),
        );
    }
}
