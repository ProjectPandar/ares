use super::direct_stl_print_vectors::{compare, rejects};

#[test]
fn attached_points_vector_matches_native() {
    compare(
        &["--slice", "0", "--head-wrap-detect-zone=10x10,20x20"],
        "head_wrap_detect_zone",
        "10x10,20x20",
        ";;;head_wrap_detect_zone",
        &[],
    );
}

#[test]
fn detached_points_vector_matches_native() {
    compare(
        &["--head-wrap-detect-zone", "10x10,20x20", "--slice", "0"],
        "head_wrap_detect_zone",
        "10x10,20x20",
        ";;;head_wrap_detect_zone",
        &[],
    );
}

#[test]
fn repeated_points_vector_appends_matches_native() {
    compare(
        &[
            "--head-wrap-detect-zone=10x10",
            "--slice",
            "0",
            "--head-wrap-detect-zone=20x20",
        ],
        "head_wrap_detect_zone",
        "10x10,20x20",
        ";;;head_wrap_detect_zone",
        &[],
    );
}

#[test]
fn trailing_comma_points_vector_matches_native() {
    compare(
        &["--head-wrap-detect-zone=10x10,20x20,", "--slice", "0"],
        "head_wrap_detect_zone",
        "10x10,20x20",
        ";;;head_wrap_detect_zone",
        &[],
    );
}

#[test]
fn garbage_points_vector_reads_as_zero_point_matches_native() {
    compare(
        &["--head-wrap-detect-zone=abcxdef", "--slice", "0"],
        "head_wrap_detect_zone",
        "0x0",
        ";;;head_wrap_detect_zone",
        &[],
    );
}

#[test]
fn single_coordinate_points_vector_reads_y_as_zero_matches_native() {
    compare(
        &["--head-wrap-detect-zone=5", "--slice", "0"],
        "head_wrap_detect_zone",
        "5x0",
        ";;;head_wrap_detect_zone",
        &[],
    );
}

#[test]
fn empty_element_points_vector_reads_as_zero_point_matches_native() {
    compare(
        &["--head-wrap-detect-zone=10x10,,20x20", "--slice", "0"],
        "head_wrap_detect_zone",
        "10x10,0x0,20x20",
        ";;;head_wrap_detect_zone",
        &[],
    );
}

#[test]
fn wrapping_points_vector_matches_native() {
    compare(
        &["--wrapping-exclude-area=10x10,20x20", "--slice", "0"],
        "wrapping_exclude_area",
        "10x10,20x20",
        ";;;wrapping_exclude_area",
        &[],
    );
}

#[test]
fn start_end_points_vector_matches_native() {
    compare(
        &["--start-end-points=31x-3,54x245", "--slice", "0"],
        "start_end_points",
        "31x-3,54x245",
        ";;;",
        &[],
    );
}

#[test]
fn extended_points_vector_is_rejected_before_input_io() {
    rejects(
        &["--slice", "0", "--head-wrap-detect-zone=10x10|20x20"],
        None,
    );
}

#[test]
fn semicolon_points_vector_is_rejected_before_input_io() {
    rejects(
        &["--slice", "0", "--head-wrap-detect-zone=10x10;20x20"],
        None,
    );
}

#[test]
fn range_points_vector_is_rejected_before_input_io() {
    rejects(&["--slice", "0", "--head-wrap-detect-zone=10..20x10"], None);
}
