use std::cmp::Ordering;

use super::{NativeDifference, compare};

const ZERO_ROTATION: &[&str] = &["--rotate", "0"];
const SCALE_THEN_ROTATE: &[&str] = &["--scale", "1.5", "--rotate", "45"];
const ROTATE_THEN_SCALE: &[&str] = &["--rotate", "45", "--scale", "1.5"];

#[test]
fn rotates_direct_stl_around_z_like_native() {
    compare(
        "rotate-z",
        &["--rotate", "45"],
        Some((ZERO_ROTATION, NativeDifference::Gcode)),
    );
    compare(
        "rotate-zero",
        ZERO_ROTATION,
        Some((&[], NativeDifference::Height(Ordering::Less))),
    );
}

#[test]
fn rotates_direct_stl_around_x_like_native() {
    compare(
        "rotate-x",
        &["--rotate-x", "90"],
        Some((&[], NativeDifference::Height(Ordering::Less))),
    );
}

#[test]
fn rotates_direct_stl_around_y_like_native() {
    compare(
        "rotate-y",
        &["--rotate-y", "90"],
        Some((&[], NativeDifference::Height(Ordering::Less))),
    );
}

#[test]
fn rotates_direct_stl_after_scaling_like_native() {
    compare(
        "scale-then-rotate",
        SCALE_THEN_ROTATE,
        Some((ROTATE_THEN_SCALE, NativeDifference::Gcode)),
    );
}

#[test]
fn rotates_direct_stl_before_scaling_like_native() {
    compare(
        "rotate-then-scale",
        ROTATE_THEN_SCALE,
        Some((SCALE_THEN_ROTATE, NativeDifference::Gcode)),
    );
}
