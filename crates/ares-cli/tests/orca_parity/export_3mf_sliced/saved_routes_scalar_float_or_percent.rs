use super::saved_routes::{assert_saved_slice, run_saved_slice};

#[test]
fn saved_slice_scalar_float_or_percent_matches_native() {
    let pair = run_saved_slice(&["--outer-wall-line-width", "0.6"]);
    assert_saved_slice(&pair, "; outer_wall_line_width = 0.6");
}

#[test]
fn saved_slice_scalar_float_or_percent_attached_matches_native() {
    let pair = run_saved_slice(&["--outer-wall-line-width=0.6"]);
    assert_saved_slice(&pair, "; outer_wall_line_width = 0.6");
}

#[test]
fn saved_slice_scalar_float_or_percent_percent_matches_native() {
    let pair = run_saved_slice(&["--outer-wall-line-width", "150%"]);
    assert_saved_slice(&pair, "; outer_wall_line_width = 150%");
}

#[test]
fn saved_slice_scalar_float_or_percent_repeated_last_wins_matches_native() {
    let pair = run_saved_slice(&[
        "--outer-wall-line-width",
        "0.5",
        "--outer-wall-line-width",
        "0.6",
    ]);
    assert_saved_slice(&pair, "; outer_wall_line_width = 0.6");
}

#[test]
fn saved_slice_scalar_float_or_percent_omission_matches_native() {
    let pair = run_saved_slice(&[]);
    assert_saved_slice(&pair, "; outer_wall_line_width = 0.45");
}
