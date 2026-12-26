use super::compare_changed_process_path;
use crate::runner::{OrcaRunner, repo_root};

#[test]
fn concentric_no_overlap_clips_to_subject_bbox() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    compare_changed_process_path(
        &runner,
        "concentric-no-overlap-subject-bbox",
        ("Creality", "Creality K1 (0.4 nozzle)"),
        &[
            ("wall_generator", "classic"),
            ("ensure_vertical_shell_thickness", "ensure_critical_only"),
            ("wall_loops", "3"),
            ("top_shell_layers", "3"),
            ("bottom_shell_layers", "3"),
            ("top_shell_thickness", "1.2"),
            ("bottom_shell_thickness", "0.6"),
            ("outer_wall_line_width", "0.55"),
            ("inner_wall_line_width", "0.5"),
            ("alternate_extra_wall", "1"),
            ("xy_contour_compensation", "-0.15"),
            ("only_one_wall_top", "0"),
            ("elefant_foot_compensation", "0"),
        ],
        &repo_root().join("OrcaSlicer/resources/handy_models/OrcaToleranceTest.drc"),
    );
}

#[test]
fn concentric_no_overlap_without_contour_compensation_control() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    compare_changed_process_path(
        &runner,
        "concentric-no-overlap-subject-bbox-control",
        ("Creality", "Creality K1 (0.4 nozzle)"),
        &[
            ("wall_generator", "classic"),
            ("ensure_vertical_shell_thickness", "ensure_critical_only"),
            ("wall_loops", "3"),
            ("top_shell_layers", "3"),
            ("bottom_shell_layers", "3"),
            ("top_shell_thickness", "1.2"),
            ("bottom_shell_thickness", "0.6"),
            ("outer_wall_line_width", "0.55"),
            ("inner_wall_line_width", "0.5"),
            ("alternate_extra_wall", "1"),
            ("xy_contour_compensation", "0"),
            ("only_one_wall_top", "0"),
            ("elefant_foot_compensation", "0"),
        ],
        &repo_root().join("OrcaSlicer/resources/handy_models/OrcaToleranceTest.drc"),
    );
}
