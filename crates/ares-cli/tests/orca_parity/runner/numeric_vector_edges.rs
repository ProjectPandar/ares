#![cfg(target_os = "linux")]

use std::{fs, path::Path, process::Command};

use serde_json::json;

#[path = "numeric_vector_edges/support.rs"]
mod support;

use super::{
    OrcaRunner,
    config_chain8::support::{check_project_fixture, fixture_root, refuse_project_code},
    preset_malformed::support as preset_support,
};
use crate::runner::repo_root;
use support::{
    EMPTY, FIXTURE0, FIXTURE1, FIXTURE2, INFO, SENTINEL, SETTINGS, SLICE_0, SLICE_1, THREE_MF,
    assert_preset_refusal, compare_preset_slice,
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
