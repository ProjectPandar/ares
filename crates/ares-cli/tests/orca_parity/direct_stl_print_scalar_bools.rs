use super::direct_stl_print_vectors::{compare, rejects};

#[test]
fn scalar_bool_omission_preserves_loaded_preset() {
    compare(&["--slice", "0"], "gcode_comments", "0", ";;;", &[]);
}

#[test]
fn bare_scalar_bool_before_input_matches_native() {
    compare(
        &["--slice", "0", "--gcode-comments"],
        "gcode_comments",
        "1",
        "gcode_comments;;;",
        &[],
    );
}

#[test]
fn attached_scalar_bool_matches_native() {
    compare(
        &["--gcode-comments=1", "--slice", "0"],
        "gcode_comments",
        "1",
        "gcode_comments;;;",
        &[],
    );
}

#[test]
fn attached_true_scalar_bool_matches_native() {
    compare(
        &["--gcode-comments=true", "--slice", "0"],
        "gcode_comments",
        "1",
        "gcode_comments;;;",
        &[],
    );
}

#[test]
fn attached_false_scalar_bool_matches_native() {
    compare(
        &["--gcode-comments=0", "--slice", "0"],
        "gcode_comments",
        "0",
        "gcode_comments;;;",
        &[],
    );
}

#[test]
fn repeated_scalar_bool_last_wins_matches_native() {
    compare(
        &["--gcode-comments=0", "--slice", "0", "--gcode-comments"],
        "gcode_comments",
        "1",
        "gcode_comments;;;",
        &[],
    );
}

#[test]
fn misspelled_scalar_bool_is_rejected_before_input_io() {
    rejects(
        &["--slice", "0", "--gcode-comments=treu", "missing.stl"],
        None,
    );
}
