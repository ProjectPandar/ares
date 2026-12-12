use super::saved_routes::{assert_saved_slice, run_saved_slice};

#[test]
fn saved_slice_points_vector_matches_native() {
    let pair = run_saved_slice(&["--head-wrap-detect-zone=10x10,20x20"]);
    assert_saved_slice(&pair, "; head_wrap_detect_zone = 10x10,20x20");
}

#[test]
fn saved_slice_detached_points_vector_matches_native() {
    let pair = run_saved_slice(&["--head-wrap-detect-zone", "10x10,20x20"]);
    assert_saved_slice(&pair, "; head_wrap_detect_zone = 10x10,20x20");
}

#[test]
fn saved_slice_repeated_points_vector_appends_matches_native() {
    let pair = run_saved_slice(&[
        "--head-wrap-detect-zone=10x10",
        "--head-wrap-detect-zone=20x20",
    ]);
    assert_saved_slice(&pair, "; head_wrap_detect_zone = 10x10,20x20");
}

#[test]
fn saved_slice_trailing_comma_points_vector_matches_native() {
    let pair = run_saved_slice(&["--head-wrap-detect-zone=10x10,20x20,"]);
    assert_saved_slice(&pair, "; head_wrap_detect_zone = 10x10,20x20");
}

#[test]
fn saved_slice_garbage_points_vector_matches_native() {
    let pair = run_saved_slice(&["--head-wrap-detect-zone=abcxdef"]);
    assert_saved_slice(&pair, "; head_wrap_detect_zone = 0x0");
}

#[test]
fn saved_slice_single_coordinate_points_vector_matches_native() {
    let pair = run_saved_slice(&["--head-wrap-detect-zone=5"]);
    assert_saved_slice(&pair, "; head_wrap_detect_zone = 5x0");
}

#[test]
fn saved_slice_empty_element_points_vector_matches_native() {
    let pair = run_saved_slice(&["--head-wrap-detect-zone=10x10,,20x20"]);
    assert_saved_slice(&pair, "; head_wrap_detect_zone = 10x10,0x0,20x20");
}

#[test]
fn saved_slice_wrapping_points_vector_matches_native() {
    let pair = run_saved_slice(&["--wrapping-exclude-area=10x10,20x20"]);
    assert_saved_slice(&pair, "; wrapping_exclude_area = 10x10,20x20");
}

#[test]
fn saved_slice_start_end_points_vector_matches_native() {
    let pair = run_saved_slice(&["--start-end-points=31x-3,54x245"]);
    assert_saved_slice(&pair, "; start_end_points = 31x-3,54x245");
}

#[test]
fn saved_slice_points_vector_omission_matches_native() {
    let pair = run_saved_slice(&[]);
    assert_saved_slice(&pair, "; head_wrap_detect_zone = ");
}
