//! `GCode.cpp:10074-10080, 10136-10142, 10160-10166, 10284-10290`:
//! Small-Area Infill Flow Compensation `gcode_comments=1` annotation parity.

use crate::{CaseInputs, OrcaRunner, VendorProfiles, runner};
use serde_json::{Value, json};

fn run_safc_comment_case(
    runner: &OrcaRunner,
    label: &str,
    process_overrides: &[(&str, Value)],
    expect_annotation: bool,
) {
    let profiles = VendorProfiles::load(
        &runner::repo_root().join("OrcaSlicer/resources/profiles"),
        "Voron",
    )
    .unwrap();
    let selection = crate::select_printer(&profiles, "Voron", "Voron 2.4 300 0.4 nozzle").unwrap();
    let machine = profiles.machine(&selection.printer).unwrap();
    let mut process = profiles.process(&selection.process).unwrap();
    crate::normalize_process_defaults(&machine, &mut process);
    process.insert("small_area_infill_flow_compensation".into(), json!("1"));
    for (key, value) in process_overrides {
        process.insert((*key).into(), value.clone());
    }
    let mut filaments = vec![profiles.filament(&selection.filaments[0]).unwrap()];
    crate::normalize_filament_defaults(&mut filaments);
    let exported = runner
        .export_case(
            &CaseInputs {
                label,
                machine: &machine,
                process: &process,
                filaments: &filaments,
            },
            &crate::smoke_overrides(),
            &runner::repo_root().join("tests/parity/cube10.stl"),
        )
        .unwrap();
    runner::application::verify_value(
        &exported.project,
        "small_area_infill_flow_compensation",
        &json!("1"),
    )
    .unwrap();
    let sliced = runner.slice_case(&exported).unwrap();
    let reference = std::str::from_utf8(&sliced.reference).unwrap();
    assert_eq!(
        reference.contains(" | Old Flow Value: "),
        expect_annotation,
        "{label}: unexpected SAFC comment presence in reference"
    );
    let outcome = crate::compare_case(&sliced);
    assert_eq!(
        outcome.status, "PASS",
        "{label}: {} {}",
        outcome.status, outcome.detail
    );
}

#[test]
fn small_area_flow_linear_comments() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    run_safc_comment_case(
        &runner,
        "gcode-comments-safc/linear",
        &[("gcode_comments", json!("1"))],
        true,
    );
}

#[test]
fn small_area_flow_arc_and_scarf_comments() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    run_safc_comment_case(
        &runner,
        "gcode-comments-safc/arc-fitting",
        &[
            ("gcode_comments", json!("1")),
            ("enable_arc_fitting", json!("1")),
            ("top_surface_pattern", json!("concentric")),
        ],
        true,
    );
    run_safc_comment_case(
        &runner,
        "gcode-comments-safc/scarf-arachne",
        &[
            ("gcode_comments", json!("1")),
            ("wall_generator", json!("arachne")),
            ("seam_slope_type", json!("all")),
        ],
        true,
    );
}

#[test]
fn small_area_flow_comments_disabled_control() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    run_safc_comment_case(
        &runner,
        "gcode-comments-safc/comments-off",
        &[("gcode_comments", json!("0"))],
        false,
    );
}
