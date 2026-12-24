use serde_json::json;

use super::super::OrcaRunner;
use super::support::{
    check_project, check_project_export_key, check_project_fixture, fixture_root, refuse_project,
    refuse_project_code,
};

const SLICE_0: &[&str] = &["--slice", "0", "--outputdir", "out"];

#[test]
fn vector_prefix_before_bad_token_matches_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = fixture_root("vector-prefix");
    let fixture1 = "tests/parity/interface-shells/two-region-prism.3mf";
    check_project(
        &runner,
        &root,
        "wipe-prefix-slice",
        &[("wipe", json!(["1", "", "maybe"]))],
        SLICE_0,
    );
    check_project_export_key(
        &runner,
        &root,
        "wipe-prefix-export",
        (fixture1, &[("wipe", json!(["0", " 1", "2"]))]),
        (
            &["--export-3mf", "out/x.3mf"],
            "wipe",
            Some(&json!(["0", "1"])),
        ),
    );
    check_project(
        &runner,
        &root,
        "soluble-prefix-slice",
        &[("filament_soluble", json!([" 1", "0", "nil", "0"]))],
        SLICE_0,
    );
    for (label, key, value, expected) in [
        ("z-hop-nil-first", "z_hop", json!(["nil", "5mm"]), json!([])),
        (
            "z-hop-nil-first-empty",
            "z_hop",
            json!(["nil", "33.3", ""]),
            json!([]),
        ),
        (
            "ints-prefix",
            "filament_map",
            json!(["1", "nil", "2"]),
            json!(["1"]),
        ),
        (
            "ints-first-nil",
            "filament_map",
            json!(["nil", "1"]),
            json!([]),
        ),
    ] {
        check_project_export_key(
            &runner,
            &root,
            label,
            (fixture1, &[(key, value)]),
            (&["--export-3mf", "out/x.3mf"], key, Some(&expected)),
        );
    }
    check_project_export_key(
        &runner,
        &root,
        "strings-prefix",
        (fixture1, &[("filament_notes", json!("a;\"bad"))]),
        (
            &["--export-3mf", "out/x.3mf"],
            "filament_notes",
            Some(&json!(["a"])),
        ),
    );
}

#[test]
fn empty_slicing_vectors_refuse_and_export_writes_empty() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = fixture_root("empty-slice");
    let fixture0 = "tests/parity/orca_cli_ender3.3mf";
    let fixture1 = "tests/parity/interface-shells/two-region-prism.3mf";
    let fixture2 = "tests/parity/bbl-type1-tower/two-categories.3mf";
    for (label, fixture, edits, key) in [
        (
            "wipe-first-bad",
            fixture2,
            vec![("wipe", json!(["", "2"]))],
            "wipe",
        ),
        ("wipe-empty", fixture2, vec![("wipe", json!([]))], "wipe"),
        (
            "z-hop-first-nil",
            fixture2,
            vec![("z_hop", json!(["nil"]))],
            "z_hop",
        ),
        (
            "density-first-nil",
            fixture1,
            vec![("filament_density", json!(["nil", "1.24"]))],
            "filament_density",
        ),
        (
            "wipe-empty-z-hop-prefix",
            fixture2,
            vec![
                ("wipe", json!([])),
                ("filament_z_hop", json!(["0.4234567", "5mm", ""])),
            ],
            "wipe",
        ),
    ] {
        refuse_project(
            &runner,
            &root,
            label,
            (fixture, &edits),
            (
                SLICE_0,
                &format!("option {key} is empty after deserialization"),
            ),
        );
    }
    check_project_export_key(
        &runner,
        &root,
        "wipe-empty-export",
        (fixture0, &[("wipe", json!(["", "2"]))]),
        (&["--export-3mf", "out/x.3mf"], "wipe", Some(&json!([]))),
    );
    check_project_export_key(
        &runner,
        &root,
        "wipe-empty-settings",
        (fixture0, &[("wipe", json!([]))]),
        (
            &["--export-settings", "out/s.json"],
            "wipe",
            Some(&json!([])),
        ),
    );
    for (label, route) in [
        ("bool-first-bad-3mf", vec!["--export-3mf", "out/x.3mf"]),
        (
            "bool-first-bad-settings",
            vec!["--export-settings", "out/s.json"],
        ),
    ] {
        check_project_export_key(
            &runner,
            &root,
            label,
            (
                fixture0,
                &[("slow_down_for_layer_cooling", json!(["2", "0"]))],
            ),
            (&route, "slow_down_for_layer_cooling", Some(&json!([]))),
        );
    }
    check_project(
        &runner,
        &root,
        "bool-first-bad-info",
        &[("slow_down_for_layer_cooling", json!(["2", "0"]))],
        &["--info"],
    );
    check_project(
        &runner,
        &root,
        "wipe-first-bad-orca",
        &[("wipe", json!(["", "2"]))],
        SLICE_0,
    );
}

#[test]
fn export_3mf_canonicalizes_scalars_like_export_settings() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = fixture_root("scalar-export");
    let fixture = "tests/parity/orca_cli_ender3.3mf";
    for (label, key, value, expected) in [
        ("line-width-leading-dot", "line_width", ".5", "0.5"),
        (
            "line-width-precision",
            "line_width",
            "0.4234567",
            "0.423457",
        ),
        ("wall-loops-plus", "wall_loops", "+5", "5"),
        ("wall-loops-suffix", "wall_loops", "3abc", "3"),
        ("wall-loops-hex", "wall_loops", "0x3", "0"),
    ] {
        check_project_export_key(
            &runner,
            &root,
            label,
            (fixture, &[(key, json!(value))]),
            (&["--export-3mf", "out/x.3mf"], key, Some(&json!(expected))),
        );
    }
}

#[test]
fn interrupted_project_writes_empty_upward_machine() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = fixture_root("upward-interrupted");
    let fixture = "tests/parity/bbl-type1-tower/h2c-0.6-two-heads.3mf";
    for (label, edits) in [
        ("raft-layers", vec![("raft_layers", json!(""))]),
        (
            "slow-down",
            vec![("slow_down_for_layer_cooling", json!(["2", "maybe"]))],
        ),
    ] {
        for (route_name, route) in [
            ("3mf", vec!["--export-3mf", "out/x.3mf"]),
            ("settings", vec!["--export-settings", "out/s.json"]),
        ] {
            check_project_export_key(
                &runner,
                &root,
                &format!("{label}-{route_name}"),
                (fixture, &edits),
                (&route, "upward_compatible_machine", Some(&json!([]))),
            );
        }
    }
    check_project_fixture(
        &runner,
        &root,
        "slow-down-slice",
        (
            "tests/parity/bbl-type1-tower/two-categories.3mf",
            &[("slow_down_for_layer_cooling", json!([" 1", "2", "1"]))],
        ),
        SLICE_0,
    );
}

#[test]
fn empty_numeric_vector_item_refuses_and_empty_wire_keeps_defined_cases() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = fixture_root("empty-numeric-item");
    let fixture0 = "tests/parity/orca_cli_ender3.3mf";
    let fixture1 = "tests/parity/interface-shells/two-region-prism.3mf";
    for (label, fixture, key, value, route, code) in [
        (
            "float-empty-middle-slice",
            fixture0,
            "z_hop",
            json!(["0.4", "", "1.25"]),
            SLICE_0,
            1,
        ),
        (
            "float-empty-middle-3mf",
            fixture0,
            "z_hop",
            json!(["0.4", "", "1.25"]),
            &["--export-3mf", "out/x.3mf"],
            243,
        ),
        (
            "float-empty-middle-settings",
            fixture0,
            "z_hop",
            json!(["0.4", "", "1.25"]),
            &["--export-settings", "out/s.json"],
            1,
        ),
        (
            "int-empty-middle",
            fixture1,
            "filament_map",
            json!(["1", "", "2"]),
            &["--export-3mf", "out/x.3mf"],
            243,
        ),
        (
            "float-vector-empty-middle",
            fixture1,
            "filament_density",
            json!(["1.24", "", "1.3"]),
            &["--export-settings", "out/s.json"],
            1,
        ),
    ] {
        refuse_project_code(
            &runner,
            &root,
            label,
            (fixture, &[(key, value)]),
            (
                route,
                code,
                &format!(
                    "option {key} has an empty numeric element; Native reads an uninitialized value (undefined behaviour)"
                ),
            ),
        );
    }
    check_project_export_key(
        &runner,
        &root,
        "float-empty-wire-pushes-zero",
        (fixture0, &[("z_hop", json!(""))]),
        (&["--export-3mf", "out/x.3mf"], "z_hop", Some(&json!(["0"]))),
    );
    check_project_export_key(
        &runner,
        &root,
        "int-empty-wire-pushes-nothing",
        (fixture0, &[("filament_map", json!(""))]),
        (
            &["--export-settings", "out/s.json"],
            "filament_map",
            Some(&json!([])),
        ),
    );
    check_project_export_key(
        &runner,
        &root,
        "trailing-empty-token-is-ignored",
        (fixture0, &[("z_hop", json!(["0.4", ""]))]),
        (
            &["--export-3mf", "out/x.3mf"],
            "z_hop",
            Some(&json!(["0.4"])),
        ),
    );
}

#[test]
fn unchecked_free_empty_lists_slice_like_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = fixture_root("empty-list-match");
    for (label, key) in [
        ("default-filament-profile", "default_filament_profile"),
        ("extruder-colour", "extruder_colour"),
        ("activate-air-filtration", "activate_air_filtration"),
        ("adaptive-pressure-advance", "adaptive_pressure_advance"),
        ("filament-wipe", "filament_wipe"),
    ] {
        check_project(&runner, &root, label, &[(key, json!([]))], SLICE_0);
    }
}
