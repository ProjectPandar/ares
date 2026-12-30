#![cfg(target_os = "linux")]

use serde_json::json;

use super::super::{
    OrcaRunner,
    config_chain8::support::{check_project_fixture, fixture_root},
    preset_malformed::support as preset_support,
};
use super::support::{
    EXPORT_FAILED, FIXTURE2, INFO, SETTINGS, SLICE_0, assert_cli_filament_map_empty_refusal,
    check_native_abort_refusal, compare_cli_filament_map,
};

#[test]
fn loaded_machine_filament_map_sentinel_keeps_mixed_temperature_error() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = preset_support::fixture_root("numeric-vector-machine-sentinel");
    for (label, value) in [
        ("overflow", json!(["1", "99999999999"])),
        ("int-max", json!(["1", i32::MAX.to_string()])),
    ] {
        for (route_label, route) in [
            ("slice", SLICE_0),
            (
                "slice-export",
                &["--slice", "0", "--export-3mf", "out/x.3mf"],
            ),
        ] {
            preset_support::check_edits_fixture(
                &runner,
                &root,
                &format!("{label}-{route_label}"),
                (FIXTURE2, &[("machine.json", "filament_map", value.clone())]),
                route,
            );
        }
        // OrcaSlicer.cpp:8476 reports the generic project-export failure after the abort.
        check_native_abort_refusal(
            &runner,
            &root,
            &format!("{label}-export-3mf"),
            (FIXTURE2, &[("machine.json", "filament_map", value.clone())]),
            (&["--export-3mf", "out/x.3mf"], EXPORT_FAILED),
        );
    }
}

#[test]
fn cli_filament_map_empty_tokens_match_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = fixture_root("numeric-vector-cli-map-empty");
    for (label, map) in [
        ("trailing-one", "1,"),
        ("trailing-two", "1,2,"),
        ("empty", ""),
    ] {
        for (route_label, route) in [("slice0", SLICE_0), ("settings", SETTINGS), ("info", INFO)] {
            let case = format!("{label}-{route_label}");
            compare_cli_filament_map(&runner, &root, &case, (FIXTURE2, map, route));
        }
    }
    for (label, map) in [("leading", ",1"), ("middle", "1,,2")] {
        for (route_label, route) in [("slice0", SLICE_0), ("settings", SETTINGS), ("info", INFO)] {
            let case = format!("{label}-{route_label}");
            assert_cli_filament_map_empty_refusal(&root, &case, (FIXTURE2, map, route));
        }
    }
}

#[test]
fn info_with_loaded_presets_validates_values() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = preset_support::fixture_root("numeric-vector-info-loaded");
    preset_support::check_edits_fixture(
        &runner,
        &root,
        "fan-info",
        (
            FIXTURE2,
            &[("pla.json", "fan_max_speed", json!(["99999999999", "80"]))],
        ),
        INFO,
    );
}

#[test]
fn info_and_slice_validate_variant_spread_values() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = fixture_root("numeric-vector-info-embedded");
    for (label, route) in [("info", INFO), ("slice0", SLICE_0)] {
        check_project_fixture(
            &runner,
            &root,
            label,
            (FIXTURE2, &[("fan_max_speed", json!(["99999999999", "80"]))]),
            route,
        );
    }
}
