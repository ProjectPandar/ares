use super::saved_routes::{assert_saved_slice, run_saved_slice};

const RECT: &str = "0x0,200x0,200x200,0x200";

#[test]
fn saved_slice_points_groups_matches_native() {
    let pair = run_saved_slice(&["--extruder-printable-area=0x0"]);
    assert_saved_slice(&pair, "; extruder_printable_area = 0x0");
}

#[test]
fn saved_slice_rectangle_points_groups_matches_native() {
    let pair = run_saved_slice(&[&format!("--extruder-printable-area={RECT}")]);
    assert_saved_slice(&pair, &format!("; extruder_printable_area = {RECT}"));
}

#[test]
fn saved_slice_multi_group_points_groups_matches_native() {
    let pair = run_saved_slice(&[&format!("--extruder-printable-area={RECT}#{RECT}")]);
    assert_saved_slice(&pair, &format!("; extruder_printable_area = {RECT}#{RECT}"));
}

#[test]
fn saved_slice_detached_points_groups_matches_native() {
    let pair = run_saved_slice(&["--extruder-printable-area", &format!("{RECT}#{RECT}")]);
    assert_saved_slice(&pair, &format!("; extruder_printable_area = {RECT}#{RECT}"));
}

#[test]
fn saved_slice_repeated_points_groups_appends_matches_native() {
    let pair = run_saved_slice(&[
        &format!("--extruder-printable-area={RECT}"),
        &format!("--extruder-printable-area={RECT}"),
    ]);
    assert_saved_slice(&pair, &format!("; extruder_printable_area = {RECT}#{RECT}"));
}

#[test]
fn saved_slice_trailing_separator_points_groups_matches_native() {
    let pair = run_saved_slice(&[&format!("--extruder-printable-area={RECT}#{RECT}#")]);
    assert_saved_slice(&pair, &format!("; extruder_printable_area = {RECT}#{RECT}"));
}

#[test]
fn saved_slice_garbage_points_groups_matches_native() {
    let pair = run_saved_slice(&["--extruder-printable-area=abcxdef"]);
    assert_saved_slice(&pair, "; extruder_printable_area = 0x0");
}

#[test]
fn saved_slice_single_coordinate_points_groups_matches_native() {
    let pair = run_saved_slice(&["--extruder-printable-area=5"]);
    assert_saved_slice(&pair, "; extruder_printable_area = 5x0");
}

#[test]
fn saved_slice_empty_element_points_groups_matches_native() {
    let pair = run_saved_slice(&["--extruder-printable-area=10x10,,20x20"]);
    assert_saved_slice(&pair, "; extruder_printable_area = 10x10,0x0,20x20");
}

#[test]
fn saved_slice_points_groups_omission_matches_native() {
    let pair = run_saved_slice(&[]);
    assert_saved_slice(&pair, "; extruder_printable_area = ");
}
