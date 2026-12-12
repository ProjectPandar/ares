use super::direct_stl_print_vectors::{compare, rejects};

#[test]
fn scalar_point_omission_preserves_loaded_preset() {
    compare(&["--slice", "0"], "best_object_pos", "0.5,0.5", ";;;", &[]);
}

#[test]
fn single_scalar_point_argument_matches_native() {
    compare(
        &["--best-object-pos", "0.6x0.4", "--slice", "0"],
        "best_object_pos",
        "0.6,0.4",
        ";;;best_object_pos",
        &[],
    );
}

#[test]
fn attached_scalar_point_matches_native() {
    compare(
        &["--best-object-pos=0.6x0.4", "--slice", "0"],
        "best_object_pos",
        "0.6,0.4",
        ";;;best_object_pos",
        &[],
    );
}

#[test]
fn comma_scalar_point_matches_native() {
    compare(
        &["--best-object-pos", "0.6,0.4", "--slice", "0"],
        "best_object_pos",
        "0.6,0.4",
        ";;;best_object_pos",
        &[],
    );
}

#[test]
fn repeated_scalar_point_last_wins_matches_native() {
    compare(
        &[
            "--best-object-pos",
            "0.1x0.1",
            "--slice",
            "0",
            "--best-object-pos",
            "0.6x0.4",
        ],
        "best_object_pos",
        "0.6,0.4",
        ";;;best_object_pos",
        &[],
    );
}

#[test]
fn scalar_point_bed_mesh_omission_preserves_loaded_preset() {
    compare(
        &["--slice", "0"],
        "bed_mesh_probe_distance",
        "50,50",
        ";;;",
        &[],
    );
}

#[test]
fn scalar_point_bed_mesh_argument_matches_native() {
    compare(
        &["--bed-mesh-probe-distance", "60x60", "--slice", "0"],
        "bed_mesh_probe_distance",
        "60,60",
        ";;;bed_mesh_probe_distance",
        &[],
    );
}

#[test]
fn malformed_scalar_point_is_rejected_before_input_io() {
    rejects(
        &["--slice", "0", "--best-object-pos", "bogus", "missing.stl"],
        None,
    );
}

#[test]
fn missing_scalar_point_operand_creates_no_artifact() {
    rejects(&["--slice", "0", "missing.stl", "--best-object-pos"], None);
}
