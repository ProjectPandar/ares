use std::f64::consts::PI;

use super::plain_raw::compare_plain_route;
use super::raw_single_matrix::{Shape, cuboid, cylinder, inexact_box, plain_3mf};

const ARRANGED: &[&str] = &[];
const ORIENT_RAW: &[&str] = &["--orient", "1", "--arrange", "0"];
const ORIENT_ARRANGED: &[&str] = &["--orient", "1"];
const CONVERT_RAW: &[&str] = &["--convert-unit", "--arrange", "0"];
const CONVERT_ARRANGED: &[&str] = &["--convert-unit"];

// Every route starts from the loaded instance `item * translate(center)`
// (bbs_3mf.cpp:2337-2358), grounded once by ensure_on_bed before unit
// conversion, orientation or arrangement (OrcaSlicer.cpp:1978).
#[test]
fn cli_top_level_export_stl_arranged_plain_rotated_about_x_matches_native() {
    compare_one(
        "arranged-plain-rotated-x",
        ARRANGED,
        &inexact_box(),
        &rotated_about_x("40 30 10"),
    );
}

#[test]
fn cli_top_level_export_stl_arranged_plain_mirrored_in_x_matches_native() {
    compare_one(
        "arranged-plain-mirrored-x",
        ARRANGED,
        &inexact_box(),
        "-1 0 0 0 1 0 0 0 1 120 10 0",
    );
}

#[test]
fn cli_top_level_export_stl_arranged_plain_cylinder_grounds_to_zero_matches_native() {
    compare_one(
        "arranged-plain-cylinder",
        ARRANGED,
        &cylinder(),
        "1 0 0 0 1 0 0 0 1 33.333 66.667 1.111",
    );
}

#[test]
fn cli_top_level_export_stl_orient_raw_plain_rotated_about_z_matches_native() {
    compare_one(
        "orient-raw-plain-rotated-z",
        ORIENT_RAW,
        &inexact_box(),
        "0 1 0 -1 0 0 0 0 1 60 70 0",
    );
}

#[test]
fn cli_top_level_export_stl_orient_arranged_plain_scaled_matches_native() {
    compare_one(
        "orient-arranged-plain-scaled",
        ORIENT_ARRANGED,
        &inexact_box(),
        "2 0 0 0 2 0 0 0 2 10 10 0",
    );
}

#[test]
fn cli_top_level_export_stl_convert_raw_plain_inch_box_matches_native() {
    compare_one(
        "convert-raw-plain-inch-box",
        CONVERT_RAW,
        &inch_box(),
        "1 0 0 0 1 0 0 0 1 1.11 2.22 0.33",
    );
}

#[test]
fn cli_top_level_export_stl_convert_raw_plain_meter_box_rotated_about_x_matches_native() {
    compare_one(
        "convert-raw-plain-meter-rotated-x",
        CONVERT_RAW,
        &cuboid([0.0011, 0.0021, 0.0003], [0.0173, 0.0097, 0.0059]),
        &rotated_about_x("0.04 0.03 0.01"),
    );
}

#[test]
fn cli_top_level_export_stl_convert_raw_plain_converts_only_the_small_object_matches_native() {
    let small = inch_box();
    let large = cuboid([0.1, 0.2, 0.3], [30.3, 20.7, 10.9]);
    compare_plain_route(
        "convert-raw-plain-mixed",
        &[(
            "model.3mf",
            plain_3mf(&[
                ("small", &small, Some("1 0 0 0 1 0 0 0 1 5.5 5.5 0")),
                ("large", &large, Some("1 0 0 0 1 0 0 0 1 40.25 50.75 1.5")),
            ]),
        )],
        (false, CONVERT_RAW),
        &["obj_1_small.stl", "obj_2_large.stl"],
    );
}

#[test]
fn cli_top_level_export_stl_convert_arranged_plain_inch_box_rotated_about_z_matches_native() {
    compare_one(
        "convert-arranged-plain-inch-rotated-z",
        CONVERT_ARRANGED,
        &inch_box(),
        "0 1 0 -1 0 0 0 0 1 6 7 0.5",
    );
}

fn compare_one(label: &str, route: &[&str], shape: &Shape, transform: &str) {
    compare_plain_route(
        label,
        &[("model.3mf", plain_3mf(&[("model", shape, Some(transform))]))],
        (false, route),
        &["obj_1_model.stl"],
    );
}

fn inch_box() -> Shape {
    cuboid([0.11, 0.21, 0.03], [1.73, 0.97, 0.59])
}

fn rotated_about_x(translation: &str) -> String {
    let (sin, cos) = (PI / 6.0).sin_cos();
    format!("1 0 0 0 {cos} {sin} 0 {} {cos} {translation}", -sin)
}
