#![cfg(target_os = "linux")]

#[path = "preset_malformed/retract_enums.rs"]
mod retract_enums;
#[path = "preset_malformed/support.rs"]
pub(crate) mod support;

use super::OrcaRunner;
use serde_json::{Value, json};
use support::{SETTINGS, SLICE, STL, THREE_MF, check, check_edits, check_load_edits, fixture_root};

#[test]
fn scalar_preset_validation_matches_native_on_exports() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = fixture_root("validation");
    let cases: [(&str, &str, &str, Value); 13] = [
        (
            "layer_height-neg5",
            "process.json",
            "layer_height",
            json!("-5"),
        ),
        (
            "layer_height-hex",
            "process.json",
            "layer_height",
            json!("0x10"),
        ),
        ("wall_loops-neg5", "process.json", "wall_loops", json!("-5")),
        (
            "density-neg5",
            "process.json",
            "sparse_infill_density",
            json!("-5"),
        ),
        (
            "density-big",
            "process.json",
            "sparse_infill_density",
            json!("99999999999"),
        ),
        (
            "outer_width-5",
            "process.json",
            "outer_wall_line_width",
            json!("5"),
        ),
        (
            "raft_layers-neg5",
            "process.json",
            "raft_layers",
            json!("-5"),
        ),
        (
            "printable_height-neg5",
            "machine.json",
            "printable_height",
            json!("-5"),
        ),
        (
            "printable_height-big",
            "machine.json",
            "printable_height",
            json!("99999999999"),
        ),
        (
            "clearance-neg5",
            "machine.json",
            "extruder_clearance_radius",
            json!("-5"),
        ),
        (
            "clearance-hex",
            "machine.json",
            "extruder_clearance_radius",
            json!("0x10"),
        ),
        (
            "top_shell_neg5",
            "process.json",
            "top_shell_thickness",
            json!("-5"),
        ),
        (
            "filament_shrink",
            "pla.json",
            "filament_shrink",
            json!("bogus%"),
        ),
    ];
    for (name, file, key, value) in cases {
        for (route_name, route) in [
            ("settings", &SETTINGS[..]),
            ("3mf", &THREE_MF[..]),
            ("stl", &STL[..]),
        ] {
            check(
                &runner,
                &root,
                &format!("{name}-{route_name}"),
                Some((file, key, value.clone())),
                route,
            );
        }
    }
}

#[test]
fn enum_and_bool_presets_substitute_like_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = fixture_root("substitution");
    let cases = [
        (
            "enum-machine",
            "machine.json",
            "gcode_flavor",
            json!("bogus"),
        ),
        (
            "enum-process",
            "process.json",
            "wall_sequence",
            json!("bogus"),
        ),
        (
            "enum-filament",
            "pla.json",
            "filament_map_mode",
            json!("bogus"),
        ),
        (
            "bool-machine",
            "machine.json",
            "scan_first_layer",
            json!("bogus"),
        ),
        (
            "bool-process",
            "process.json",
            "enable_support",
            json!("bogus"),
        ),
        (
            "bool-filament",
            "pla.json",
            "filament_soluble",
            json!(["bogus"]),
        ),
    ];
    for (name, file, key, value) in cases {
        for (route_name, route) in [
            ("slice", &SLICE[..]),
            ("settings", &SETTINGS[..]),
            ("3mf", &THREE_MF[..]),
        ] {
            check(
                &runner,
                &root,
                &format!("{name}-{route_name}"),
                Some((file, key, value.clone())),
                route,
            );
        }
    }
}

#[test]
fn wrong_json_type_presets_log_and_continue_like_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = fixture_root("json-type");
    let cases = [
        ("machine", "machine.json", "extruder_clearance_radius"),
        ("process", "process.json", "layer_height"),
        ("filament", "pla.json", "filament_shrink"),
    ];
    for (name, file, key) in cases {
        for (route_name, route) in [
            ("slice", &SLICE[..]),
            ("settings", &SETTINGS[..]),
            ("3mf", &THREE_MF[..]),
        ] {
            check(
                &runner,
                &root,
                &format!("{name}-{route_name}"),
                Some((file, key, json!({"bad": 1}))),
                route,
            );
        }
    }
}

#[test]
fn repeated_preset_namings_report_each_read_like_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = fixture_root("json-type-duplicate");
    let routes = [
        ("slice", &SLICE[..]),
        ("settings", &SETTINGS[..]),
        ("3mf", &THREE_MF[..]),
    ];
    let same_file_twice = [
        "--load-settings",
        "machine.json;process.json",
        "--load-filaments",
        "pla.json;pla.json",
    ];
    let machine_and_filament = [
        "--load-settings",
        "machine.json;process.json",
        "--load-filaments",
        "machine.json;petg.json",
    ];
    for (route_name, route) in routes {
        check_load_edits(
            &runner,
            &root,
            &format!("filament-named-twice-{route_name}"),
            &[("pla.json", "filament_shrink", json!({"bad": 1}))],
            &same_file_twice,
            route,
        );
        check_load_edits(
            &runner,
            &root,
            &format!("machine-as-filament-{route_name}"),
            &[(
                "machine.json",
                "extruder_clearance_radius",
                json!({"bad": 1}),
            )],
            &machine_and_filament,
            route,
        );
    }
}

#[test]
fn invalid_nozzle_diameter_vector_entry_matches_export_settings() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = fixture_root("vector-entry");
    check_edits(
        &runner,
        &root,
        "nozzle-entry-settings",
        &[
            ("machine.json", "nozzle_diameter", json!(["0.4", "bogus"])),
            (
                "machine.json",
                "extruder_type",
                json!(["Direct Drive", "Direct Drive"]),
            ),
            (
                "machine.json",
                "nozzle_volume_type",
                json!(["Standard", "Standard"]),
            ),
        ],
        &SETTINGS,
    );
}

#[test]
fn valid_nozzle_diameters_export_routes_match_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = fixture_root("valid-nozzles");
    let edits = [
        ("machine.json", "nozzle_diameter", json!(["0.4", "0.4"])),
        (
            "machine.json",
            "extruder_type",
            json!(["Direct Drive", "Direct Drive"]),
        ),
        (
            "machine.json",
            "nozzle_volume_type",
            json!(["Standard", "Standard"]),
        ),
        (
            "machine.json",
            "printer_extruder_variant",
            json!(["Direct Drive Standard", "Direct Drive Standard"]),
        ),
        ("machine.json", "printer_extruder_id", json!(["1", "2"])),
    ];
    for (route_name, route) in [
        ("settings", &SETTINGS[..]),
        ("slice", &SLICE[..]),
        ("3mf", &THREE_MF[..]),
    ] {
        check_edits(
            &runner,
            &root,
            &format!("valid-nozzles-{route_name}"),
            &edits,
            route,
        );
    }
}
