use super::direct_stl_print_vectors::{compare, rejects};

#[test]
fn scalar_percent_omission_preserves_loaded_preset() {
    compare(
        &["--slice", "0"],
        "sparse_infill_density",
        "15%",
        ";;;",
        &[],
    );
}

#[test]
fn single_scalar_percent_argument_matches_native() {
    compare(
        &["--sparse-infill-density", "40%", "--slice", "0"],
        "sparse_infill_density",
        "40%",
        "sparse_infill_density;;;",
        &[],
    );
}

#[test]
fn attached_scalar_percent_matches_native() {
    compare(
        &["--sparse-infill-density=40%", "--slice", "0"],
        "sparse_infill_density",
        "40%",
        "sparse_infill_density;;;",
        &[],
    );
}

#[test]
fn bare_scalar_percent_matches_native() {
    compare(
        &["--sparse-infill-density", "40", "--slice", "0"],
        "sparse_infill_density",
        "40%",
        "sparse_infill_density;;;",
        &[],
    );
}

#[test]
fn repeated_scalar_percent_last_wins_matches_native() {
    compare(
        &[
            "--sparse-infill-density",
            "20%",
            "--slice",
            "0",
            "--sparse-infill-density",
            "40%",
        ],
        "sparse_infill_density",
        "40%",
        "sparse_infill_density;;;",
        &[],
    );
}

#[test]
fn malformed_scalar_percent_is_rejected_before_input_io() {
    rejects(
        &[
            "--slice",
            "0",
            "--sparse-infill-density",
            "bad%",
            "missing.stl",
        ],
        None,
    );
}

#[test]
fn trailing_junk_scalar_percent_matches_native() {
    compare(
        &["--sparse-infill-density", "40junk%", "--slice", "0"],
        "sparse_infill_density",
        "40%",
        "sparse_infill_density;;;",
        &[],
    );
}

#[test]
fn comma_suffix_scalar_percent_matches_native() {
    compare(
        &["--sparse-infill-density=40%,bad", "--slice", "0"],
        "sparse_infill_density",
        "40%",
        "sparse_infill_density;;;",
        &[],
    );
}

#[test]
fn bare_trailing_junk_scalar_percent_matches_native() {
    compare(
        &["--sparse-infill-density", "40junk", "--slice", "0"],
        "sparse_infill_density",
        "40%",
        "sparse_infill_density;;;",
        &[],
    );
}

#[test]
fn missing_scalar_percent_operand_creates_no_artifact() {
    rejects(
        &["--slice", "0", "missing.stl", "--sparse-infill-density"],
        None,
    );
}
