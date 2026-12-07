use super::{INVALID_PARAMS_EXIT, compare_slice_with_exit};

#[test]
fn direct_stl_repetition_count_one_keeps_the_slice_like_native() {
    compare_slice_with_exit(("0", Some("1")), 1, Some("0"), false, 0);
}

#[test]
fn direct_stl_repetition_count_zero_keeps_the_slice_like_native() {
    compare_slice_with_exit(("0", Some("0")), 1, Some("0"), false, 0);
}

#[test]
fn direct_stl_negative_repetition_count_keeps_the_slice_like_native() {
    compare_slice_with_exit(("0", Some("-1")), 1, Some("0"), false, 0);
}

#[test]
fn direct_stl_rejects_active_repetition_when_slicing_all_plates() {
    compare_slice_with_exit(("0", Some("2")), 1, Some("0"), false, INVALID_PARAMS_EXIT);
}

#[test]
fn direct_stl_rejects_active_repetition_for_a_plate_without_loaded_membership() {
    compare_slice_with_exit(("1", Some("2")), 1, Some("0"), false, INVALID_PARAMS_EXIT);
}
