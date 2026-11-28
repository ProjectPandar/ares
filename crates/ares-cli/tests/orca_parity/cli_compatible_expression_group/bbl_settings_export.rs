use serde_json::{Map, Value, json};
use std::{collections::BTreeSet, fs, path::Path};

use super::{OrcaRunner, Stage, run_installed_pair, stages};

const CUBE: &[u8] = include_bytes!("../../../../../tests/parity/cube10.stl");
const MACHINE_PROCESS: &str = "machine.json;process.json";
const REPEATED_PLA: &str = "pla.json;pla.json";
const PRESETS: &[(&str, &[u8])] = &[
    (
        "machine.json",
        include_bytes!("../../../../../tests/parity/bbl-explicit-settings/machine.json"),
    ),
    (
        "process.json",
        include_bytes!("../../../../../tests/parity/bbl-explicit-settings/process.json"),
    ),
    (
        "pla.json",
        include_bytes!("../../../../../tests/parity/bbl-explicit-settings/pla.json"),
    ),
    (
        "petg.json",
        include_bytes!("../../../../../tests/parity/bbl-explicit-settings/petg.json"),
    ),
];
const PLA: &str = "CR-PLA @Ender-3-all";
const PETG: &str = "CR-PETG @Ender-3-all";

#[test]
fn repeated_explicit_filament_disables_the_tower_and_marks_the_process_dirty() {
    compare(Some(Some(REPEATED_PLA)), PLA, "0", "enable_prime_tower");
}

#[test]
fn distinct_explicit_filaments_keep_the_tower_and_replace_the_second_slot() {
    compare(Some(Some("pla.json;petg.json")), PETG, "1", "");
}

#[test]
fn explicit_machine_and_process_keep_the_saved_filament_slots() {
    compare(Some(None), PLA, "1", "");
}

#[test]
fn saved_settings_without_explicit_presets_keep_the_tower_and_both_slots() {
    compare(None, PLA, "1", "");
}

#[test]
fn filament_only_export_disables_the_tower_for_a_repeated_filament() {
    compare_export_bytes(
        &["--load-filaments", REPEATED_PLA],
        [PLA, PLA],
        ["1", "1"],
        "0",
    );
}

#[test]
fn filament_only_export_uses_the_explicit_flow_for_both_slots() {
    compare_export_bytes(
        &["--load-filaments", "flow.json;flow.json"],
        [PLA, PLA],
        ["0.97", "0.97"],
        "0",
    );
}

#[test]
fn filament_only_export_preserves_the_tower_with_distinct_filaments() {
    compare_export_bytes(
        &["--load-filaments", "flow.json;petg.json"],
        [PLA, PETG],
        ["0.97", "1"],
        "1",
    );
}

#[test]
fn settings_export_preserves_retained_and_full_explicit_controls() {
    compare_export_bytes(&[], [PLA, PLA], ["1", "1"], "1");
    for (files, flow) in [(REPEATED_PLA, "1"), ("flow.json;flow.json", "0.97")] {
        compare_export_bytes(
            &[
                "--load-settings",
                MACHINE_PROCESS,
                "--load-filaments",
                files,
            ],
            [PLA, PLA],
            [flow, flow],
            "0",
        );
    }
}

fn compare_export_bytes(presets: &[&str], filaments: [&str; 2], flow: [&str; 2], tower: &str) {
    let mut argv = vec!["--export-settings", "settings.json"];
    argv.extend_from_slice(presets);
    argv.push("input.3mf");
    let prepare = |root: &Path, runner: &OrcaRunner| {
        export_cube(root, runner);
        let original = fs::read(root.join("pla.json")).unwrap();
        let mut edited: Value = serde_json::from_slice(&original).unwrap();
        edited["filament_flow_ratio"] = json!(["0.97"]);
        fs::write(root.join("flow.json"), serde_json::to_vec(&edited).unwrap()).unwrap();
    };
    let (root, native, ares) = run_installed_pair(prepare, &argv, Stage::Export, "settings.json");
    let native_settings: Value = serde_json::from_slice(&native).unwrap();
    assert_eq!(native_settings["filament_settings_id"], json!(filaments));
    assert_eq!(native_settings["filament_flow_ratio"], json!(flow));
    assert_eq!(native_settings["enable_prime_tower"], tower);
    assert!(native == ares, "settings bytes differ: {root:?}");
}

fn export_cube(root: &Path, runner: &OrcaRunner) {
    fs::write(root.join("cube.stl"), CUBE).unwrap();
    for (name, bytes) in PRESETS {
        fs::write(root.join(name), bytes).unwrap();
    }
    stages::run(
        runner.bin(),
        [
            "--export-3mf",
            "input.3mf",
            "--load-settings",
            MACHINE_PROCESS,
            "--load-filaments",
            REPEATED_PLA,
            "cube.stl",
        ]
        .map(str::to_owned),
        Stage::Export,
        root,
    )
    .unwrap_or_else(|error| panic!("{error}; {root:?}"));
}

fn compare(presets: Option<Option<&str>>, second_filament: &str, tower: &str, process_dirty: &str) {
    let mut argv = vec!["--export-settings", "settings.json"];
    if let Some(filaments) = presets {
        argv.extend(["--load-settings", MACHINE_PROCESS]);
        if let Some(filaments) = filaments {
            argv.extend(["--load-filaments", filaments]);
        }
    }
    argv.push("input.3mf");
    let (root, native, ares) =
        run_installed_pair(export_cube, &argv, Stage::Export, "settings.json");
    let native: Map<String, Value> = serde_json::from_slice(&native).unwrap();
    let ares: Map<String, Value> = serde_json::from_slice(&ares).unwrap();
    assert_eq!(
        native["filament_settings_id"],
        json!([PLA, second_filament])
    );
    assert_eq!(native["enable_prime_tower"], tower);
    assert_eq!(
        native["different_settings_to_system"],
        json!([process_dirty, "", "", ""])
    );
    let differences = native
        .keys()
        .chain(ares.keys())
        .filter(|key| native.get(*key) != ares.get(*key))
        .collect::<BTreeSet<_>>();
    assert!(
        differences.is_empty(),
        "different settings {differences:?}; {root:?}"
    );
}
