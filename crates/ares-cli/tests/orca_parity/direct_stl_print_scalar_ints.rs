use super::direct_stl_print_vectors::{compare, rejects};

#[test]
fn scalar_int_omission_preserves_loaded_preset() {
    compare(&["--slice", "0"], "wall_loops", "2", ";;;", &[]);
}

#[test]
fn single_scalar_int_argument_matches_native() {
    compare(
        &["--wall-loops", "3", "--slice", "0"],
        "wall_loops",
        "3",
        "wall_loops;;;",
        &[],
    );
}

#[test]
fn attached_scalar_int_matches_native() {
    compare(
        &["--wall-loops=3", "--slice", "0"],
        "wall_loops",
        "3",
        "wall_loops;;;",
        &[],
    );
}

#[test]
fn repeated_scalar_int_last_wins_matches_native() {
    compare(
        &["--wall-loops", "1", "--slice", "0", "--wall-loops", "3"],
        "wall_loops",
        "3",
        "wall_loops;;;",
        &[],
    );
}

#[test]
fn malformed_scalar_int_is_rejected_before_input_io() {
    rejects(
        &["--slice", "0", "--wall-loops", "bad", "missing.stl"],
        None,
    );
}

#[test]
fn trailing_junk_scalar_int_matches_native() {
    compare(
        &["--wall-loops", "3junk", "--slice", "0"],
        "wall_loops",
        "3",
        "wall_loops;;;",
        &[],
    );
}

#[test]
fn decimal_point_scalar_int_matches_native() {
    compare(
        &["--wall-loops=1.5", "--slice", "0"],
        "wall_loops",
        "1",
        "wall_loops;;;",
        &[],
    );
}

#[test]
fn comma_suffix_scalar_int_matches_native() {
    compare(
        &["--wall-loops=3,bad", "--slice", "0"],
        "wall_loops",
        "3",
        "wall_loops;;;",
        &[],
    );
}

#[test]
fn exponent_suffix_scalar_int_matches_native() {
    compare(
        &["--wall-loops=3e1", "--slice", "0"],
        "wall_loops",
        "3",
        "wall_loops;;;",
        &[],
    );
}

#[test]
fn hex_prefix_scalar_int_matches_native() {
    compare(
        &["--wall-loops=0x10", "--slice", "0"],
        "wall_loops",
        "0",
        "wall_loops;;;",
        &[],
    );
}

#[test]
fn plus_sign_scalar_int_matches_native() {
    compare(
        &["--wall-loops=+3", "--slice", "0"],
        "wall_loops",
        "3",
        "wall_loops;;;",
        &[],
    );
}

#[test]
fn leading_whitespace_scalar_int_matches_native() {
    compare(
        &["--wall-loops", " 3", "--slice", "0"],
        "wall_loops",
        "3",
        "wall_loops;;;",
        &[],
    );
}

#[test]
fn trailing_whitespace_scalar_int_matches_native() {
    compare(
        &["--wall-loops=3 ", "--slice", "0"],
        "wall_loops",
        "3",
        "wall_loops;;;",
        &[],
    );
}

#[test]
fn missing_scalar_int_operand_creates_no_artifact() {
    rejects(&["--slice", "0", "missing.stl", "--wall-loops"], None);
}
