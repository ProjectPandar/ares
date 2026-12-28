//! Export-route refusals after dynamic grouping (`ToolOrdering.cpp:3052-3095`).
use std::fs;
use std::process::Command;

use serde_json::{Value, json};

use crate::OrcaRunner;
use crate::runner::repo_root;

const KINDS: &[(&str, &str)] = &[
    ("filament_map_mode", "scalar"),
    ("prime_volume_mode", "scalar"),
    ("print_sequence", "scalar"),
    ("enable_prime_tower", "bool-scalar"),
    ("prime_tower_skip_points", "bool-scalar"),
    ("enable_filament_dynamic_map", "bool-scalar"),
    ("has_filament_switcher", "bool-scalar"),
    ("support_fast_purge_mode", "bool-scalar"),
    ("outer_wall_filament_id", "scalar"),
    ("support_filament", "scalar"),
    ("support_interface_filament", "scalar"),
    ("other_layers_print_sequence_nums", "scalar"),
    ("filament_type", "strings"),
    ("filament_colour", "strings"),
    ("extruder_nozzle_stats", "strings"),
    ("extruder_ams_count", "strings"),
    ("filament_map", "vector"),
    ("filament_volume_map", "vector"),
    ("filament_nozzle_map", "vector"),
    ("filament_extruder_compatibility", "vector"),
    ("filament_printable", "vector"),
    ("extruder_max_nozzle_count", "vector"),
    ("first_layer_print_sequence", "vector"),
    ("other_layers_print_sequence", "vector"),
    ("flush_volumes_matrix", "vector"),
    ("flush_multiplier", "vector"),
    ("extruder_printable_height", "vector"),
    ("filament_is_support", "bool-vector"),
    ("filament_soluble", "bool-vector"),
    ("nozzle_volume_type", "vector"),
    ("extruder_printable_area", "points-groups"),
];

fn joined(value: &Value, separator: &str) -> String {
    value
        .as_array()
        .unwrap()
        .iter()
        .map(|item| item.as_str().unwrap())
        .collect::<Vec<_>>()
        .join(separator)
}

pub(super) fn cli_args(updates: &Value) -> Vec<String> {
    let mut args = Vec::new();
    for (key, kind) in KINDS {
        let Some(value) = updates.get(*key) else {
            continue;
        };
        let flag = format!("--{}", key.replace('_', "-"));
        match *kind {
            "scalar" => {
                args.push(flag);
                args.push(value.as_str().unwrap().to_owned());
            }
            "bool-scalar" => args.push(format!("{flag}={}", value.as_str().unwrap())),
            "strings" => {
                args.push(flag);
                args.push(joined(value, ";"));
            }
            "vector" => {
                args.push(flag);
                args.push(joined(value, ","));
            }
            "bool-vector" => args.push(format!("{flag}={}", joined(value, ","))),
            "points-groups" => {
                args.push(flag);
                args.push(joined(value, "#"));
            }
            _ => unreachable!(),
        }
    }
    args
}

fn export_failure(fixture: &str, updates: &Value, expected: &str) {
    let runner = OrcaRunner::from_env()
        .unwrap()
        .expect("Native harness required");
    let root = tempfile::Builder::new()
        .prefix("dynamic-group-export-")
        .tempdir_in(crate::artifacts::root_from_env().unwrap())
        .unwrap()
        .keep();
    let input = root.join("input.3mf");
    fs::copy(repo_root().join("tests/parity").join(fixture), &input).unwrap();
    let options = cli_args(updates);
    let mut runs = Vec::new();
    for (name, bin) in [
        ("native", runner.bin().to_owned()),
        ("ares", env!("CARGO_BIN_EXE_ares").into()),
    ] {
        let cwd = root.join(name);
        fs::create_dir_all(cwd.join("out")).unwrap();
        let output = Command::new(&bin)
            .current_dir(&cwd)
            .args([
                "--debug",
                "0",
                "--outputdir",
                "out",
                "--slice",
                "0",
                "--export-3mf",
                "out.3mf",
            ])
            .args(&options)
            .arg(&input)
            .output()
            .unwrap();
        runs.push((cwd, output));
    }
    let (native_cwd, native) = &runs[0];
    let (ares_cwd, ares) = &runs[1];
    assert_eq!(ares.status.code(), native.status.code(), "{root:?}");
    assert_eq!(ares.stdout, native.stdout, "{root:?}");
    assert_eq!(ares.stderr, native.stderr, "{root:?}");
    assert_eq!(
        String::from_utf8_lossy(&native.stderr).trim_end(),
        expected,
        "{root:?}"
    );
    let native_result: Value =
        serde_json::from_slice(&fs::read(native_cwd.join("out/result.json")).unwrap()).unwrap();
    let ares_result: Value =
        serde_json::from_slice(&fs::read(ares_cwd.join("out/result.json")).unwrap()).unwrap();
    for field in ["return_code", "error_string", "plate_index"] {
        assert_eq!(ares_result[field], native_result[field], "{field} {root:?}");
    }
    assert!(!ares_cwd.join("out/out.3mf").exists(), "{root:?}");
    assert!(!native_cwd.join("out/out.3mf").exists(), "{root:?}");
}

fn h2c_four_updates(dynamic: &str) -> Value {
    json!({
        "filament_colour": ["#2233EE", "#88FF00", "#884400", "#22CC44"],
        "flush_volumes_matrix": [
            "0", "195", "135", "119", "195", "0", "103", "77",
            "135", "103", "0", "204", "119", "77", "204", "0",
            "0", "126", "68", "117", "126", "0", "167", "162",
            "68", "167", "0", "142", "117", "162", "142", "0"
        ],
        "flush_multiplier": ["0.50", "0.30"],
        "prime_volume_mode": "Fast",
        "enable_prime_tower": "0",
        "filament_extruder_compatibility": ["8", "1", "8", "25"],
        "filament_printable": ["3", "0", "3", "0"],
        "extruder_printable_height": ["325", "5"],
        "extruder_printable_area": [
            "0x0,330x0,330x320,0x320",
            "0x0,20x0,20x10,0x10"
        ],
        "enable_filament_dynamic_map": dynamic,
        "has_filament_switcher": "1",
        "support_fast_purge_mode": "1",
        "nozzle_volume_type": ["Hybrid", "High Flow"],
        "extruder_nozzle_stats": ["High Flow#2", "Standard#2|High Flow#1"],
        "extruder_max_nozzle_count": ["1", "1"],
        "extruder_ams_count": ["", ""],
        "filament_map": ["2", "1", "1", "1"],
        "filament_volume_map": ["1", "1", "1", "1"],
        "filament_nozzle_map": ["0", "1", "1", "1"],
        "prime_tower_skip_points": "0"
    })
}

#[test]
fn dynamic_group_result_uses_planned_nozzle_list() {
    export_failure(
        "filament-group-flush-mechanisms/h2c_auto_flush_h2c_four_flush_split_defined_xy.3mf",
        &h2c_four_updates("1"),
        "Flush volumes matrix do not match to the correct size!",
    );
}

#[test]
fn mixed_slot_grouping_checks_nozzle_inventory_first() {
    let updates = json!({
        "filament_colour": ["#884400", "#22CC44", "#00FF88", "#EE2222"],
        "flush_volumes_matrix": [
            "0", "79", "129", "181", "79", "0", "112", "174",
            "129", "112", "0", "102", "181", "174", "102", "0",
            "0", "153", "103", "123", "153", "0", "118", "120",
            "103", "118", "0", "199", "123", "120", "199", "0"
        ],
        "flush_multiplier": ["0.20", "1.20"],
        "prime_volume_mode": "Saving",
        "enable_prime_tower": "1",
        "filament_map": ["1", "1"],
        "filament_volume_map": ["1", "1"],
        "filament_nozzle_map": ["1", "0"],
        "filament_extruder_compatibility": ["0", "3", "18", "19"],
        "filament_printable": ["3", "3", "0", "3"],
        "extruder_printable_height": ["325", "1"],
        "extruder_printable_area": [
            "0x0,256x0,256x256,0x256",
            "0x0,10x0,10x10,0x10"
        ],
        "nozzle_volume_type": ["TPU High Flow", "TPU High Flow"],
        "extruder_nozzle_stats": ["Extra High Flow#1", "Standard#1"],
        "extruder_max_nozzle_count": ["5", "5"],
        "extruder_ams_count": ["1#4", "1#2"],
        "filament_map_mode": "Auto For Match",
        "print_sequence": "by object",
        "outer_wall_filament_id": "1",
        "support_filament": "1",
        "support_interface_filament": "2",
        "first_layer_print_sequence": ["3", "2", "1", "4"],
        "other_layers_print_sequence": ["2", "4", "4", "3", "1", "2"],
        "other_layers_print_sequence_nums": "1",
        "prime_tower_skip_points": "0"
    });
    export_failure(
        "nozzle-reader-clearance/mixed.3mf",
        &updates,
        "No valid nozzle found. Please check nozzle count.",
    );
}

#[test]
fn static_printable_check_precedes_config_export_matrix_refusal() {
    export_failure(
        "filament-group-flush-mechanisms/h2c_auto_flush_h2c_four_flush_split_defined_xy.3mf",
        &h2c_four_updates("0"),
        "Grouping error: PLA cannot be placed in the right nozzle",
    );
}

#[test]
fn mixed_slot_plate_check_precedes_map_admission() {
    let updates = json!({
        "print_sequence": "by object",
        "outer_wall_filament_id": "4",
        "support_filament": "4",
        "support_interface_filament": "4",
        "first_layer_print_sequence": ["1", "2", "3", "4"],
        "other_layers_print_sequence": ["2", "3", "4", "1", "2", "3"],
        "other_layers_print_sequence_nums": "1",
        "filament_extruder_compatibility": ["0", "9", "19", "19"],
        "filament_printable": ["1", "3", "1", "3"],
        "extruder_printable_height": ["5", "325"],
        "extruder_printable_area": [
            "0x0,20x0,20x10,0x10",
            "0x0,256x0,256x256,0x256"
        ],
        "filament_type": ["TPU", "PETG", "ABS", "PLA-S"],
        "filament_is_support": ["0", "1", "0", "1"],
        "filament_soluble": ["1", "0", "0", "0"],
        "filament_map_mode": "Nozzle Manual",
        "prime_tower_skip_points": "0"
    });
    export_failure(
        "nozzle-reader-clearance/mixed-short-matrix.3mf",
        &updates,
        "",
    );
}

#[test]
fn tpu_manual_multi_nozzle_validates_manual_assignment() {
    let updates = json!({
        "print_sequence": "by object",
        "outer_wall_filament_id": "2",
        "support_filament": "1",
        "support_interface_filament": "2",
        "first_layer_print_sequence": ["2", "3", "1"],
        "other_layers_print_sequence": ["1", "5", "3", "1", "2"],
        "other_layers_print_sequence_nums": "1",
        "enable_filament_dynamic_map": "0",
        "has_filament_switcher": "1",
        "support_fast_purge_mode": "1",
        "filament_map": ["2", "2", "2"],
        "filament_volume_map": ["1", "0", "0"],
        "filament_nozzle_map": ["0", "0", "0"],
        "filament_type": ["TPU", "TPU", "TPU"],
        "filament_is_support": ["1", "0", "1"],
        "filament_soluble": ["1", "0", "0"],
        "prime_tower_skip_points": "0"
    });
    export_failure(
        "filament-group-flush-mechanisms/h2c_manual_multi_nozzle_two_filaments.3mf",
        &updates,
        "Group error in manual mode. Please check nozzle count or regroup.",
    );
}
