use super::direct_stl_print_vectors::{compare, rejects};

#[test]
fn scalar_float_omission_preserves_loaded_preset() {
    compare(&["--slice", "0"], "layer_height", "0.2", ";;;", &[]);
}

#[test]
fn single_scalar_float_argument_matches_native() {
    compare(
        &["--layer-height", "0.3", "--slice", "0"],
        "layer_height",
        "0.3",
        "layer_height;;;",
        &[],
    );
}

#[test]
fn attached_scalar_float_matches_native() {
    compare(
        &["--layer-height=0.3", "--slice", "0"],
        "layer_height",
        "0.3",
        "layer_height;;;",
        &[],
    );
}

#[test]
fn repeated_scalar_float_last_wins_matches_native() {
    compare(
        &[
            "--layer-height",
            "0.25",
            "--slice",
            "0",
            "--layer-height",
            "0.3",
        ],
        "layer_height",
        "0.3",
        "layer_height;;;",
        &[],
    );
}

#[test]
fn malformed_scalar_float_is_rejected_before_input_io() {
    rejects(
        &["--slice", "0", "--layer-height", "bad", "missing.stl"],
        None,
    );
}

#[test]
fn trailing_junk_scalar_float_matches_native() {
    compare(
        &["--layer-height", "0.3junk", "--slice", "0"],
        "layer_height",
        "0.3",
        "layer_height;;;",
        &[],
    );
}

#[test]
fn comma_suffix_scalar_float_matches_native() {
    compare(
        &["--layer-height=0.3,bad", "--slice", "0"],
        "layer_height",
        "0.3",
        "layer_height;;;",
        &[],
    );
}

#[test]
fn leading_whitespace_scalar_float_matches_native() {
    compare(
        &["--layer-height", " 0.3", "--slice", "0"],
        "layer_height",
        "0.3",
        "layer_height;;;",
        &[],
    );
}

#[test]
fn hex_prefix_scalar_float_matches_native() {
    compare(
        &["--infill-direction=0x10", "--slice", "0"],
        "infill_direction",
        "0",
        "infill_direction;;;",
        &[],
    );
}

#[test]
fn missing_scalar_float_operand_creates_no_artifact() {
    rejects(&["--slice", "0", "missing.stl", "--layer-height"], None);
}
