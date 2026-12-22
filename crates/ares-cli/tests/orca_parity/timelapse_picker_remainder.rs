//! Native-backed coverage for the remaining TimelapsePosPicker cases.

use ares_core::GenerationMetadata;

use crate::{OrcaRunner, runner::native_api_cli::NativeCase};

use super::export_3mf_sliced_rejection::rewrite_project;

fn rewrite_settings(project: &[u8], edit: impl Fn(&mut serde_json::Value)) -> Vec<u8> {
    rewrite_project(project, |name, content| {
        if name != "Metadata/project_settings.config" {
            return content.to_owned();
        }
        let mut settings: serde_json::Value = serde_json::from_str(content).unwrap();
        edit(&mut settings);
        serde_json::to_string(&settings).unwrap()
    })
}

fn compare(project: &[u8], label: &str, marker: &str) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let case = NativeCase::slice_live(&runner, project, label);
    assert!(
        case.native.lines().any(|line| line.starts_with(marker)),
        "Native output did not render {marker}"
    );
    case.compare(GenerationMetadata::default());
}

#[test]
fn by_object_printed_history_selects_positions_and_clear_to_x0() {
    let template = "TIMELAPSE_BY_OBJECT clear={clear_to_x0} x={timelapse_pos_x} y={timelapse_pos_y} safe={has_timelapse_safe_pos}\n";
    let project = rewrite_settings(
        include_bytes!("../../../../tests/parity/filament-group-sequential/by-object.3mf"),
        |settings| settings["time_lapse_gcode"] = serde_json::json!(template),
    );
    compare(
        &project,
        "timelapse-picker-by-object-",
        "TIMELAPSE_BY_OBJECT ",
    );
}

#[test]
fn traditional_by_object_uses_object_center_and_path_collision() {
    let template = "TIMELAPSE_OBJECT_PICK x={timelapse_pos_x} y={timelapse_pos_y} safe={has_timelapse_safe_pos} clear={clear_to_x0}\n";
    let project = rewrite_project(
        include_bytes!("../../../../tests/parity/timelapse-object-exclusions/h2c-snapshot.3mf"),
        |name, content| {
            if name == "Metadata/project_settings.config" {
                let mut settings: serde_json::Value = serde_json::from_str(content).unwrap();
                settings["print_sequence"] = serde_json::json!("by object");
                settings["time_lapse_gcode"] = serde_json::json!(template);
                serde_json::to_string(&settings).unwrap()
            } else if name == "3D/3dmodel.model" {
                content
                    .replace(
                        "transform=\"1 0 0 0 1 0 0 0 1 115.4 166 5\"",
                        "transform=\"1 0 0 0 1 0 0 0 1 60 70 5\"",
                    )
                    .replace(
                        "transform=\"1 0 0 0 1 0 0 0 1 115.4 154 5\"",
                        "transform=\"1 0 0 0 1 0 0 0 1 190 70 5\"",
                    )
                    .replace(
                        "transform=\"1 0 0 0 1 0 0 0 1 127.4 166 5\"",
                        "transform=\"1 0 0 0 1 0 0 0 1 125 210 5\"",
                    )
            } else {
                content.to_owned()
            }
        },
    );
    compare(
        &project,
        "timelapse-picker-object-pick-",
        "TIMELAPSE_OBJECT_PICK ",
    );
}

#[test]
fn smooth_raft_uses_all_layer_exclusions() {
    let template = "TIMELAPSE_SMOOTH_RAFT x={timelapse_pos_x} y={timelapse_pos_y} safe={has_timelapse_safe_pos}\n";
    let project = rewrite_settings(
        include_bytes!("../../../../tests/parity/support-continuity/raft28-type1-smooth-tower.3mf"),
        |settings| settings["time_lapse_gcode"] = serde_json::json!(template),
    );
    compare(
        &project,
        "timelapse-picker-smooth-raft-",
        "TIMELAPSE_SMOOTH_RAFT ",
    );
}
