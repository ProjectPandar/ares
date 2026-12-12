use super::direct_stl_print_vectors::compare;

#[test]
fn point_x_spelled_best_object_pos_matches_native() {
    compare(
        &["--best-object-pos=0.5x0.5", "--slice", "0"],
        "best_object_pos",
        "0.5,0.5",
        ";;;best_object_pos",
        &[],
    );
}

#[test]
fn point_comma_spelled_best_object_pos_matches_native() {
    compare(
        &["--best-object-pos=0.5,0.5", "--slice", "0"],
        "best_object_pos",
        "0.5,0.5",
        ";;;best_object_pos",
        &[],
    );
}

#[test]
fn point_bed_mesh_min_matches_native() {
    compare(
        &["--bed-mesh-min=-100x-100", "--slice", "0"],
        "bed_mesh_min",
        "-100,-100",
        ";;;bed_mesh_min",
        &[],
    );
}
