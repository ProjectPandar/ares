//! Empty command-line vector values match Native defaults and exported empty
//! lists (`Config.cpp:1784-1925`, `Config.hpp:676-682`; ARD-0132).
#![cfg(target_os = "linux")]

use std::path::Path;

use super::project_preset_support::{
    artifact_root, compare_output, compare_settings_json, native_environment, repo, run,
};

const ROUTES: [&str; 3] = ["slice", "settings", "stl"];

const PANIC_KEYS: [&str; 7] = [
    "cool_plate_temp",
    "cool_plate_temp_initial_layer",
    "filament_type",
    "nozzle_temperature",
    "nozzle_temperature_initial_layer",
    "temperature_vitrification",
    "printable_area",
];

fn preset_args() -> Vec<String> {
    let dir = repo().join("tests/parity/bbl-explicit-settings");
    let machine = dir.join("machine.json");
    let process = dir.join("process.json");
    let filament = dir.join("pla.json");
    vec![
        "--outputdir".to_owned(),
        "out".to_owned(),
        "--load-settings".to_owned(),
        format!("{};{}", machine.display(), process.display()),
        "--load-filaments".to_owned(),
        filament.display().to_string(),
    ]
}

fn route_args(route: &str) -> Vec<String> {
    match route {
        "slice" => vec![
            "--slice".to_owned(),
            "0".to_owned(),
            "--arrange".to_owned(),
            "1".to_owned(),
        ],
        "settings" => vec![
            "--export-settings".to_owned(),
            "out/settings.json".to_owned(),
        ],
        "stl" => vec!["--export-stl".to_owned()],
        _ => unreachable!(),
    }
}

fn compare_case(root: &Path, label: &str, extra: &[String], route: &str) {
    let case = root.join(format!("{label}-{route}"));
    let mut args = preset_args();
    args.extend_from_slice(extra);
    args.extend(route_args(route));
    let input = repo().join("tests/parity/cube10.stl");
    let native = run(&case, "native", &args, &input);
    let ares = run(&case, "ares", &args, &input);
    assert_eq!(
        native.0,
        Some(0),
        "{label}/{route}: native exit: {case:?}: {}",
        String::from_utf8_lossy(&native.2)
    );
    let outputs: &[&str] = match route {
        "slice" => &["out/plate_1.gcode"],
        "stl" => &["out/stl/obj_1_cube10.stl"],
        _ => &[],
    };
    compare_output(&case, &native, &ares, outputs);
    if route == "settings" {
        compare_settings_json(
            &case,
            &native.3.join("out/settings.json"),
            &ares.3.join("out/settings.json"),
        );
    }
}

fn fop_keys() -> Vec<&'static str> {
    ares_core::option_definitions()
        .iter()
        .filter(|definition| definition.kind == ares_core::OptionValueKind::FloatsOrPercents)
        .map(|definition| definition.key)
        .filter(|key| *key != "internal_bridge_speed")
        .collect()
}

fn empty_option(key: &str) -> Vec<String> {
    vec![format!("--{}", key.replace('_', "-")), String::new()]
}

#[test]
fn empty_floats_or_percents_lists_match_native_on_all_routes() {
    let Some(_) = native_environment::binary("ARES_ORCA_BIN") else {
        return;
    };
    let keys = fop_keys();
    assert_eq!(keys.len(), 12, "float-or-percent option family changed");
    let root = artifact_root("empty-cli-fop-");
    for key in keys {
        let extra = empty_option(key);
        for route in ROUTES {
            compare_case(&root, key, &extra, route);
        }
    }
}

#[test]
fn empty_filament_and_printer_vector_lists_match_native_on_all_routes() {
    let Some(_) = native_environment::binary("ARES_ORCA_BIN") else {
        return;
    };
    let root = artifact_root("empty-cli-panic-");
    for key in PANIC_KEYS {
        let extra = empty_option(key);
        for route in ROUTES {
            compare_case(&root, key, &extra, route);
        }
    }
}

#[test]
fn repeated_empty_load_file_operands_match_native_on_all_routes() {
    let Some(_) = native_environment::binary("ARES_ORCA_BIN") else {
        return;
    };
    let root = artifact_root("empty-cli-load-");
    for (label, flag) in [
        ("load-settings", "--load-settings"),
        ("load-filaments", "--load-filaments"),
    ] {
        let extra = vec![flag.to_owned(), String::new()];
        for route in ROUTES {
            compare_case(&root, label, &extra, route);
        }
    }
}

#[test]
fn empty_filament_settings_id_matches_native_on_all_routes() {
    let Some(_) = native_environment::binary("ARES_ORCA_BIN") else {
        return;
    };
    let root = artifact_root("empty-cli-filament-id-");
    let extra = vec!["--filament-settings-id".to_owned(), String::new()];
    for route in ROUTES {
        compare_case(&root, "filament-settings-id", &extra, route);
    }
}
