use std::cmp::Ordering;

use super::{NativeDifference, compare};

const ROTATE_X: &[&str] = &["--rotate-x", "90"];

#[test]
fn ensure_on_bed_lifts_the_rotated_stl_like_native() {
    compare(
        "ensure-on-bed",
        &["--rotate-x", "90", "--ensure-on-bed"],
        Some((ROTATE_X, NativeDifference::Height(Ordering::Greater))),
    );
}

#[test]
fn ensure_on_bed_zero_keeps_the_rotated_stl_pose_like_native() {
    compare(
        "ensure-on-bed-zero",
        &["--rotate-x", "90", "--ensure-on-bed=0"],
        Some((ROTATE_X, NativeDifference::Height(Ordering::Equal))),
    );
}

#[test]
fn orient_auto_preserves_the_imported_stl_pose_like_native() {
    compare(
        "orient-auto",
        &["--orient", "2"],
        Some((&[], NativeDifference::Height(Ordering::Equal))),
    );
}
