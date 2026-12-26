use super::compare_changed_process_path;
use crate::runner::{OrcaRunner, repo_root};

#[test]
fn auto_lift_overhang_clip_uses_plate_frame() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    compare_changed_process_path(
        &runner,
        "auto-lift-plate-frame-benchy",
        ("BBL", "Bambu Lab X1 Carbon 0.4 nozzle"),
        &[
            ("wall_generator", "classic"),
            ("make_overhang_printable", "1"),
            ("make_overhang_printable_angle", "60"),
            ("make_overhang_printable_hole_size", "8"),
            ("xy_contour_compensation", "0.2"),
            ("raft_layers", "1"),
            ("brim_type", "no_brim"),
        ],
        &repo_root().join("OrcaSlicer/resources/handy_models/3DBenchy.drc"),
    );
}

#[test]
fn auto_lift_overhang_clip_without_raft_control() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    compare_changed_process_path(
        &runner,
        "auto-lift-plate-frame-benchy-no-raft",
        ("BBL", "Bambu Lab X1 Carbon 0.4 nozzle"),
        &[
            ("wall_generator", "classic"),
            ("make_overhang_printable", "1"),
            ("make_overhang_printable_angle", "60"),
            ("make_overhang_printable_hole_size", "8"),
            ("xy_contour_compensation", "0.2"),
            ("raft_layers", "0"),
            ("brim_type", "no_brim"),
        ],
        &repo_root().join("OrcaSlicer/resources/handy_models/3DBenchy.drc"),
    );
}
