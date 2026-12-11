use super::saved_routes::{assert_saved_slice, run_saved_slice};

#[test]
fn saved_slice_scalar_percent_matches_native() {
    let pair = run_saved_slice(&["--sparse-infill-density", "40%"]);
    assert_saved_slice(&pair, "; sparse_infill_density = 40%");
}

#[test]
fn saved_slice_scalar_percent_attached_matches_native() {
    let pair = run_saved_slice(&["--sparse-infill-density=40%"]);
    assert_saved_slice(&pair, "; sparse_infill_density = 40%");
}

#[test]
fn saved_slice_scalar_percent_bare_matches_native() {
    let pair = run_saved_slice(&["--sparse-infill-density", "40"]);
    assert_saved_slice(&pair, "; sparse_infill_density = 40%");
}

#[test]
fn saved_slice_scalar_percent_repeated_last_wins_matches_native() {
    let pair = run_saved_slice(&[
        "--sparse-infill-density",
        "20%",
        "--sparse-infill-density",
        "40%",
    ]);
    assert_saved_slice(&pair, "; sparse_infill_density = 40%");
}

#[test]
fn saved_slice_scalar_percent_omission_matches_native() {
    let pair = run_saved_slice(&[]);
    assert_saved_slice(&pair, "; sparse_infill_density = 15%");
}
