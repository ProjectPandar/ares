use super::direct_stl_print_vectors::{compare, rejects};

#[test]
fn single_scalar_float_or_percent_argument_matches_native() {
    compare(
        &["--outer-wall-line-width", "0.6", "--slice", "0"],
        "outer_wall_line_width",
        "0.6",
        "outer_wall_line_width;;;",
        &[],
    );
}

#[test]
fn attached_scalar_float_or_percent_matches_native() {
    compare(
        &["--outer-wall-line-width=0.6", "--slice", "0"],
        "outer_wall_line_width",
        "0.6",
        "outer_wall_line_width;;;",
        &[],
    );
}

#[test]
fn percent_scalar_float_or_percent_matches_native() {
    compare(
        &["--outer-wall-line-width", "150%", "--slice", "0"],
        "outer_wall_line_width",
        "150%",
        "outer_wall_line_width;;;",
        &[],
    );
}

#[test]
fn repeated_scalar_float_or_percent_last_wins_matches_native() {
    compare(
        &[
            "--outer-wall-line-width",
            "0.5",
            "--slice",
            "0",
            "--outer-wall-line-width",
            "0.6",
        ],
        "outer_wall_line_width",
        "0.6",
        "outer_wall_line_width;;;",
        &[],
    );
}

#[test]
fn malformed_scalar_float_or_percent_is_rejected_before_input_io() {
    rejects(
        &[
            "--slice",
            "0",
            "--outer-wall-line-width",
            "0.6,bad",
            "missing.stl",
        ],
        None,
    );
}

#[test]
fn missing_scalar_float_or_percent_operand_creates_no_artifact() {
    rejects(
        &["--slice", "0", "missing.stl", "--outer-wall-line-width"],
        None,
    );
}
