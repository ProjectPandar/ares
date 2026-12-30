#![cfg(target_os = "linux")]

use std::{fs, path::Path, process::Command};

use serde_json::json;

#[path = "numeric_vector_edges/remainder.rs"]
mod remainder;
#[path = "numeric_vector_edges/support.rs"]
mod support;

use super::{
    OrcaRunner,
    config_chain8::support::{check_project_fixture, fixture_root, refuse_project_code},
    preset_malformed::support as preset_support,
};
use crate::runner::repo_root;
use support::{
    EMPTY, EXPORT_FAILED, FIXTURE0, FIXTURE1, FIXTURE2, INFO, SENTINEL, SETTINGS, SLICE_0, SLICE_1,
    THREE_MF, assert_preset_refusal, compare_cli_filament_map, compare_preset_slice,
};

#[test]
fn embedded_bool_warning_keeps_raw_array_spaces() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = fixture_root("numeric-vector-warning-spaces");
    check_project_fixture(
        &runner,
        &root,
        "soluble-space-settings",
        (FIXTURE1, &[("filament_soluble", json!([" 1", "maybe"]))]),
        SETTINGS,
    );
    check_project_fixture(
        &runner,
        &root,
        "wipe-space-3mf",
        (FIXTURE0, &[("wipe", json!(["0", "  x", "1", " 1"]))]),
        THREE_MF,
    );
}
#[test]
fn preset_config_errors_use_251_and_validation_keeps_194() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = preset_support::fixture_root("numeric-vector-preset-exit");
    preset_support::check(
        &runner,
        &root,
        "density-nil-settings",
        Some((
            "pla.json",
            "filament_density",
            json!(["1.24", "nil", "", "1.24"]),
        )),
        &preset_support::SETTINGS,
    );
    preset_support::check(
        &runner,
        &root,
        "zhop-nil-3mf",
        Some(("machine.json", "z_hop", json!([" 2.5 ", "nil"]))),
        &preset_support::THREE_MF,
    );
    preset_support::check(
        &runner,
        &root,
        "density-nil-slice",
        Some((
            "pla.json",
            "filament_density",
            json!(["1.24", "nil", "", "1.24"]),
        )),
        &preset_support::SLICE,
    );
    preset_support::check(
        &runner,
        &root,
        "preset-validation-194",
        None,
        &preset_support::SLICE,
    );
}
#[test]
fn empty_float_numeric_element_is_typed_refusal() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = fixture_root("numeric-vector-empty-float");
    for (label, fixture, key, value, route) in [
        (
            "density-settings",
            FIXTURE1,
            "filament_density",
            json!([" 1.5 ", "", "0.85", "1.24"]),
            SETTINGS,
        ),
        (
            "diameter-slice",
            FIXTURE2,
            "filament_diameter",
            json!([" 1.75 ", "", "2.85", " 1.75 "]),
            SLICE_0,
        ),
    ] {
        refuse_project_code(
            &runner,
            &root,
            label,
            (fixture, &[(key, value)]),
            (route, 1, &format!("option {key} {EMPTY}")),
        );
    }
    assert_preset_refusal(
        &root,
        "preset-density-empty",
        (
            FIXTURE1,
            &[(
                "pla.json",
                "filament_density",
                json!(["1.24", "", "", "1.24"]),
            )],
        ),
        SETTINGS,
        "filament_density",
    );
    assert_preset_refusal(
        &root,
        "preset-diameter-empty",
        (
            FIXTURE1,
            &[("pla.json", "filament_diameter", json!(["1.75", "", ""]))],
        ),
        &preset_support::SLICE,
        "filament_diameter",
    );
}
#[test]
fn integer_sentinel_parses_but_refuses_at_serialization() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = fixture_root("numeric-vector-integer-sentinel");
    for (label, fixture, value) in [
        ("overflow", FIXTURE0, json!(["1", "99999999999"])),
        ("int-max", FIXTURE1, json!(["1", i32::MAX.to_string()])),
        ("overflow-wide", FIXTURE2, json!(["1", "99999999999"])),
    ] {
        for (route_label, route) in [("slice0", SLICE_0), ("slice1", SLICE_1), ("info", INFO)] {
            check_project_fixture(
                &runner,
                &root,
                &format!("{label}-{route_label}"),
                (fixture, &[("filament_map", value.clone())]),
                route,
            );
        }
        refuse_project_code(
            &runner,
            &root,
            &format!("{label}-settings-refusal"),
            (fixture, &[("filament_map", value.clone())]),
            (SETTINGS, 1, SENTINEL),
        );
        refuse_project_code(
            &runner,
            &root,
            &format!("{label}-3mf-refusal"),
            (fixture, &[("filament_map", value.clone())]),
            (THREE_MF, 243, EXPORT_FAILED),
        );
    }
    refuse_project_code(
        &runner,
        &root,
        "embedded-overflow-settings",
        (FIXTURE0, &[("filament_map", json!(["1", "99999999999"]))]),
        (SETTINGS, 1, SENTINEL),
    );
    refuse_project_code(
        &runner,
        &root,
        "embedded-overflow-3mf",
        (FIXTURE2, &[("filament_map", json!(["1", "99999999999"]))]),
        (THREE_MF, 243, EXPORT_FAILED),
    );
    compare_preset_slice(
        &runner,
        &root,
        "preset-machine-slice-ender",
        (
            FIXTURE0,
            &[("machine.json", "filament_map", json!(["1", "99999999999"]))],
        ),
        false,
    );
    for (label, route) in [
        ("preset-machine-slice-two", SLICE_1),
        ("preset-machine-info-two", INFO),
    ] {
        preset_support::check(
            &runner,
            &root,
            label,
            Some(("machine.json", "filament_map", json!(["1", "99999999999"]))),
            route,
        );
    }
    preset_support::check(
        &runner,
        &root,
        "preset-pla-nozzle-temperature-settings",
        Some((
            "pla.json",
            "nozzle_temperature",
            json!(["220", "99999999999"]),
        )),
        &preset_support::SETTINGS,
    );
    preset_support::check(
        &runner,
        &root,
        "preset-pla-nozzle-temperature-slice",
        Some((
            "pla.json",
            "nozzle_temperature",
            json!(["220", "99999999999"]),
        )),
        &preset_support::SLICE,
    );
    preset_support::check(
        &runner,
        &root,
        "preset-pla-nozzle-temperature-3mf",
        Some((
            "pla.json",
            "nozzle_temperature",
            json!(["220", "99999999999"]),
        )),
        &preset_support::THREE_MF,
    );
    for (label, route) in [
        ("nozzle-temperature-info", INFO),
        ("nozzle-temperature-slice", SLICE_0),
    ] {
        refuse_project_code(
            &runner,
            &root,
            label,
            (
                FIXTURE0,
                &[("nozzle_temperature", json!(["220", "99999999999"]))],
            ),
            (route, 1, SENTINEL),
        );
    }
    let cwd = root.join("cli-override");
    fs::create_dir_all(cwd.join("out")).unwrap();
    fs::write(
        cwd.join("input.3mf"),
        fs::read(repo_root().join(FIXTURE0)).unwrap(),
    )
    .unwrap();
    let output = Command::new(Path::new(env!("CARGO_BIN_EXE_ares")))
        .current_dir(&cwd)
        .args([
            "--filament-map",
            "1,99999999999",
            "--slice",
            "0",
            "--outputdir",
            "out",
            "input.3mf",
        ])
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&output.stderr).contains(SENTINEL));
    check_project_fixture(
        &runner,
        &root,
        "nil-prefix-export",
        (FIXTURE2, &[("filament_map", json!(["+1", "nil", ""]))]),
        THREE_MF,
    );
}
#[test]
fn z_hop_empty_and_nil_use_typed_refusal_and_preset_exit() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = fixture_root("numeric-vector-z-hop");
    refuse_project_code(
        &runner,
        &root,
        "embedded-empty-3mf",
        (FIXTURE1, &[("z_hop", json!(["0.4", "", "", "1.25"]))]),
        (THREE_MF, 1, &format!("option z_hop {EMPTY}")),
    );
    assert_preset_refusal(
        &root,
        "preset-empty-slice",
        (
            FIXTURE1,
            &[("machine.json", "z_hop", json!(["1.25", "abc", "", "0.4"]))],
        ),
        &preset_support::SLICE,
        "z_hop",
    );
    preset_support::check(
        &runner,
        &root,
        "preset-nil-3mf",
        Some(("machine.json", "z_hop", json!([" 2.5 ", "abc", "nil"]))),
        &preset_support::THREE_MF,
    );
}

#[test]
fn cli_filament_map_uses_native_integer_prefix_parsing() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = fixture_root("numeric-vector-cli-map-prefix");
    for (row_label, row) in [
        ("decimal", "1.5,1"),
        ("suffix", "1abc,2"),
        ("plus", "+1,1"),
        ("word", "abc,1"),
        ("negative-overflow", "2,-99999999999"),
    ] {
        for (route_label, route) in [("slice0", SLICE_0), ("settings", SETTINGS)] {
            compare_cli_filament_map(
                &runner,
                &root,
                &format!("{row_label}-{route_label}"),
                (FIXTURE1, row, route),
            );
        }
    }
}

#[test]
fn preset_option_log_names_the_file_with_the_bad_value() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = preset_support::fixture_root("numeric-vector-second-file");
    for (label, route) in [
        (
            "petg-density-slice0",
            &["--slice", "0", "--outputdir", "out"][..],
        ),
        ("petg-density-slice1", &preset_support::SLICE[..]),
        ("petg-density-settings", &preset_support::SETTINGS[..]),
    ] {
        preset_support::check(
            &runner,
            &root,
            label,
            Some((
                "petg.json",
                "filament_density",
                json!(["1.24", "nil", "", "1.24"]),
            )),
            route,
        );
    }
}
