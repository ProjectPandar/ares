//! `GCode.cpp:1068, 1156, 1240, 1516, 1543, 1547, 1744, 1808`:
//! `gcode_comments=1` travel comment parity across Type-0/Type-2 and Type-1 wipe towers.

use crate::{CaseInputs, OrcaRunner, VendorProfiles, runner};
use serde_json::{Value, json};

struct TowerCommentCase<'a> {
    label: &'a str,
    vendor: &'a str,
    printer: &'a str,
    filament_names: &'a [&'a str],
    process_overrides: &'a [(&'a str, Value)],
    expected_comment: &'a str,
}

fn run_tower_comment_case(runner: &OrcaRunner, case: &TowerCommentCase<'_>) {
    let profiles = VendorProfiles::load(
        &runner::repo_root().join("OrcaSlicer/resources/profiles"),
        case.vendor,
    )
    .unwrap();
    let selection = crate::select_printer(&profiles, case.vendor, case.printer).unwrap();
    let mut machine = profiles.machine(&selection.printer).unwrap();
    if case.vendor == "Creality" {
        machine.insert("wipe_tower_type".into(), json!("type2"));
        machine.insert("single_extruder_multi_material".into(), json!("1"));
        machine.insert("filament_map_mode".into(), json!("Manual"));
        machine.insert("filament_map".into(), json!(["1", "1"]));
    } else if case.printer.contains("H2D") {
        machine.insert("filament_map_mode".into(), json!("Manual"));
        machine.insert("filament_map".into(), json!(["1", "2"]));
    }
    let mut process = profiles.process(&selection.process).unwrap();
    crate::normalize_process_defaults(&machine, &mut process);
    for (key, value) in [
        ("gcode_comments", json!("1")),
        ("enable_prime_tower", json!("1")),
        ("outer_wall_filament_id", json!("1")),
        ("inner_wall_filament_id", json!("2")),
    ] {
        process.insert(key.into(), value);
    }
    for (key, value) in case.process_overrides {
        process.insert((*key).into(), value.clone());
    }
    let mut filaments = if case.filament_names.is_empty() {
        vec![profiles.filament(&selection.filaments[0]).unwrap(); 2]
    } else {
        case.filament_names
            .iter()
            .map(|name| profiles.filament(name).unwrap())
            .collect()
    };
    crate::normalize_filament_defaults(&mut filaments);
    for (filament, color) in filaments.iter_mut().zip(["#F2754E", "#0000FF"]) {
        filament.insert("filament_colour".into(), json!([color]));
    }
    let exported = runner
        .export_case(
            &CaseInputs {
                label: case.label,
                machine: &machine,
                process: &process,
                filaments: &filaments,
            },
            &crate::smoke_overrides(),
            &runner::repo_root().join("tests/parity/cube10.stl"),
        )
        .unwrap();
    runner::application::verify_value(&exported.project, "gcode_comments", &json!("1")).unwrap();
    let sliced = runner.slice_case(&exported).unwrap();
    let reference = std::str::from_utf8(&sliced.reference).unwrap();
    assert!(
        reference.contains(case.expected_comment),
        "{}: reference must exercise `{}`",
        case.label,
        case.expected_comment
    );
    let outcome = crate::compare_case(&sliced);
    assert_eq!(
        outcome.status, "PASS",
        "{}: {} {}",
        case.label, outcome.status, outcome.detail
    );
}

#[test]
fn wipe_tower_type1_start_pos_comments() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    run_tower_comment_case(
        &runner,
        &TowerCommentCase {
            label: "gcode-comments-wt/x1c-direct",
            vendor: "BBL",
            printer: "Bambu Lab X1 Carbon 0.4 nozzle",
            filament_names: &[],
            process_overrides: &[
                ("curr_bed_type", json!("Textured PEI Plate")),
                ("wipe_tower_x", json!(["175"])),
                ("wipe_tower_y", json!(["175"])),
            ],
            expected_comment: " ; Move to start pos\n",
        },
    );
    run_tower_comment_case(
        &runner,
        &TowerCommentCase {
            label: "gcode-comments-wt/x1c-acp-timelapse",
            vendor: "BBL",
            printer: "Bambu Lab X1 Carbon 0.4 nozzle",
            filament_names: &[],
            process_overrides: &[
                ("curr_bed_type", json!("Textured PEI Plate")),
                ("wipe_tower_x", json!(["175"])),
                ("wipe_tower_y", json!(["175"])),
                ("avoid_crossing_perimeters", json!("1")),
                ("timelapse_type", json!("1")),
            ],
            expected_comment: " ; Move to start pos\n",
        },
    );
}

#[test]
fn wipe_tower_type1_nozzle_change_start_pos_comments() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    run_tower_comment_case(
        &runner,
        &TowerCommentCase {
            label: "gcode-comments-wt/h2d-nozzle-change",
            vendor: "BBL",
            printer: "Bambu Lab H2D 0.4 nozzle",
            filament_names: &["Bambu PLA Basic @BBL H2D", "Bambu PLA Basic @BBL H2D"],
            process_overrides: &[
                ("curr_bed_type", json!("Textured PEI Plate")),
                ("prime_tower_skip_points", json!("0")),
                ("wipe_tower_x", json!(["220"])),
                ("wipe_tower_y", json!(["220"])),
            ],
            expected_comment: " ; Move to nozzle change start pos\n",
        },
    );
}

#[test]
fn wipe_tower_type0_travel_comment_control() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    run_tower_comment_case(
        &runner,
        &TowerCommentCase {
            label: "gcode-comments-wt/ender3-type2",
            vendor: "Creality",
            printer: "Creality Ender-3 0.4 nozzle",
            filament_names: &[],
            process_overrides: &[
                ("wipe_tower_x", json!(["150"])),
                ("wipe_tower_y", json!(["150"])),
            ],
            expected_comment: " ; Travel to a Wipe Tower\n",
        },
    );
}
