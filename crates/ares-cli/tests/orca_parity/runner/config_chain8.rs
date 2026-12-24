#![cfg(target_os = "linux")]

#[path = "config_chain8/support.rs"]
pub(crate) mod support;

use serde_json::json;

use super::{OrcaRunner, preset_malformed::support as preset_support};
use support::{
    check_direct_stl_process, check_project, check_project_fixture_config, fixture_root,
    refuse_project,
};

const SLICE_0: &[&str] = &["--slice", "0", "--outputdir", "out"];
const PRESET_SETTINGS: &[&str] = &["--export-settings", "out/s.json"];
const PRESET_THREE_MF: &[&str] = &["--export-3mf", "out/x.3mf"];
const PRESET_SLICE: &[&str] = &["--slice", "1", "--outputdir", "out"];

#[test]
fn project_integer_prefixes_match_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = fixture_root("project-int");
    for (label, value) in [
        ("suffix", "3abc"),
        ("comma", "3,7"),
        ("float", "3.7"),
        ("leading-space-plus", "  +5"),
        ("negative", "-7"),
        ("overflow", "99999999999"),
        ("empty", ""),
    ] {
        check_project(
            &runner,
            &root,
            label,
            &[("wall_loops", json!(value))],
            SLICE_0,
        );
    }
}

#[test]
fn project_partial_load_and_bool_refusal_match_contract() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = fixture_root("project-partial");
    check_project(
        &runner,
        &root,
        "word-substitution",
        &[("filament_soluble", json!(["maybe"]))],
        SLICE_0,
    );
    for (label, key, value, expected) in [
        (
            "invalid-late",
            "slow_down_for_layer_cooling",
            json!(["2"]),
            "option slow_down_for_layer_cooling is empty after deserialization",
        ),
        (
            "nil-nonnullable",
            "filament_soluble",
            json!(["nil"]),
            "option filament_soluble is empty after deserialization",
        ),
    ] {
        refuse_project(
            &runner,
            &root,
            label,
            ("tests/parity/orca_cli_ender3.3mf", &[(key, value)]),
            (SLICE_0, expected),
        );
    }
    check_project(
        &runner,
        &root,
        "invalid-early-unchecked-list",
        &[("activate_air_filtration", json!(["2"]))],
        SLICE_0,
    );
    check_project(
        &runner,
        &root,
        "repair-skipped-after-early-failure",
        &[
            ("support_type", json!("hybrid(auto)")),
            (
                "different_settings_to_system",
                json!(["wall_sequence", "", ""]),
            ),
            ("bottom_shell_layers", json!("99999999999")),
        ],
        SLICE_0,
    );
    check_project(
        &runner,
        &root,
        "repair-skipped-after-late-failure",
        &[
            ("support_type", json!("hybrid(auto)")),
            (
                "different_settings_to_system",
                json!(["wall_sequence", "", ""]),
            ),
            ("wall_loops", json!("99999999999")),
        ],
        SLICE_0,
    );
}

#[test]
fn project_filament_map_and_density_match_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = fixture_root("project-map-density");
    check_project(
        &runner,
        &root,
        "filament-map-longer",
        &[("filament_map", json!(["1", "2", "1"]))],
        SLICE_0,
    );
    check_project_fixture_config(
        &runner,
        &root,
        "filament-map-longer-two-nozzles",
        (
            "tests/parity/bbl-type1-tower/h2c-0.6-two-heads.3mf",
            &[("filament_map", json!(["1", "2", "1", "2"]))],
        ),
        SLICE_0,
    );
    check_project(
        &runner,
        &root,
        "density-precision",
        &[("filament_density", json!(["1.2345678"]))],
        SLICE_0,
    );
}

#[test]
fn scalar_precision_survives_slicing() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = fixture_root("precision");
    for (key, value) in [
        ("outer_wall_line_width", "0.4234567"),
        ("outer_wall_speed", "47.1234567"),
        ("default_acceleration", "1234567.8"),
    ] {
        preset_support::check(
            &runner,
            &root,
            &format!("preset-{key}"),
            Some(("process.json", key, json!(value))),
            PRESET_SLICE,
        );
        check_project(
            &runner,
            &root,
            &format!("project-{key}"),
            &[(key, json!(value))],
            SLICE_0,
        );
    }
    for (key, value) in [
        ("layer_height", "0.1234567"),
        ("sparse_infill_density", "13.7654321%"),
        ("infill_direction", "33.3333333"),
    ] {
        check_direct_stl_process(
            &runner,
            &root,
            &format!("direct-stl-{key}"),
            key,
            json!(value),
        );
    }
}

#[test]
fn preset_file_integer_prefixes_match_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = fixture_root("preset-int");
    for (label, value) in [
        ("suffix", "3abc"),
        ("leading-space-plus", "  +5"),
        ("negative", "-7"),
        ("overflow", "99999999999"),
        ("empty", ""),
    ] {
        for (route_name, route) in [
            ("settings", PRESET_SETTINGS),
            ("3mf", PRESET_THREE_MF),
            ("slice", PRESET_SLICE),
        ] {
            preset_support::check(
                &runner,
                &root,
                &format!("{label}-{route_name}"),
                Some(("process.json", "wall_loops", json!(value))),
                route,
            );
        }
    }
}

#[test]
fn preset_file_bool_vectors_match_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = fixture_root("preset-bool");
    for (label, file, key, value) in [
        (
            "word-substitution",
            "pla.json",
            "filament_soluble",
            json!(["maybe"]),
        ),
        (
            "invalid-token",
            "process.json",
            "slow_down_for_layer_cooling",
            json!(["2"]),
        ),
        (
            "nil-nonnullable",
            "pla.json",
            "filament_soluble",
            json!(["nil"]),
        ),
    ] {
        for (route_name, route) in [
            ("settings", PRESET_SETTINGS),
            ("3mf", PRESET_THREE_MF),
            ("slice", PRESET_SLICE),
        ] {
            preset_support::check(
                &runner,
                &root,
                &format!("{label}-{route_name}"),
                Some((file, key, value.clone())),
                route,
            );
        }
    }
    preset_support::check_edits(
        &runner,
        &root,
        "bad-bool-before-bad-number",
        &[
            ("process.json", "activate_air_filtration", json!(["2"])),
            ("process.json", "wall_loops", json!("99999999999")),
        ],
        PRESET_SETTINGS,
    );
}

#[path = "config_chain8/followup.rs"]
mod followup;
#[path = "config_chain8/lead_rework.rs"]
mod lead_rework;
