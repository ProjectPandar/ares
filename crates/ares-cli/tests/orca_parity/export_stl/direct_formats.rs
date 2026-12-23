use std::fs;

use super::direct_format_helpers::{
    AMF_MULTI, AMF_NAMED, AMF_SHIFTED, AMF_UNNAMED, OBJ, VALID_OLTP, assert_unnamed_warning, case,
    compare_success, runner, scale_amf, scale_obj,
};

const OBJ_OUT: &[&str] = &["out/result.json", "out/stl/obj_1_cube.obj.stl"];
const OBJ_PLURAL: &[&str] = &["out/plurals/obj_1_cube.obj.stl", "out/result.json"];
const AMF_OUT: &[&str] = &["out/result.json", "out/stl/obj_1_Probe Cube.stl"];
const AMF_PLURAL: &[&str] = &["out/plurals/obj_1_Probe Cube.stl", "out/result.json"];
const OLTP_OUT: &[&str] = &["out/result.json", "out/stl/obj_1_valid.oltp.stl"];
const OLTP_PLURAL: &[&str] = &["out/plurals/obj_1_valid.oltp.stl", "out/result.json"];

#[test]
fn cli_export_stl_oltp_matches_native() {
    let Some(runner) = runner() else {
        return;
    };
    for (label, extra, plural, slice_route) in [
        (
            "oltp-raw",
            &["--arrange", "0", "--orient", "0"][..],
            false,
            false,
        ),
        (
            "oltp-orient",
            &["--arrange", "0", "--orient", "1"][..],
            false,
            false,
        ),
        (
            "oltp-arrange",
            &["--arrange", "1", "--orient", "0"][..],
            false,
            false,
        ),
        ("oltp-default", &[][..], false, false),
        (
            "oltp-unit",
            &["--arrange", "0", "--orient", "0", "--convert-unit"][..],
            false,
            false,
        ),
        (
            "oltp-repair",
            &["--arrange", "0", "--orient", "0", "--repair"][..],
            false,
            false,
        ),
        (
            "oltp-plural",
            &["--arrange", "0", "--orient", "0"][..],
            true,
            false,
        ),
        (
            "oltp-slice",
            &["--arrange", "0", "--orient", "0"][..],
            false,
            true,
        ),
    ] {
        let expected = if plural { OLTP_PLURAL } else { OLTP_OUT };
        compare_success(
            &runner,
            label,
            ("valid.oltp", VALID_OLTP),
            &case(true, extra, plural, slice_route),
            expected,
        );
    }
}

#[test]
fn cli_export_stl_obj_actions_match_native() {
    let Some(runner) = runner() else {
        return;
    };
    for (label, extra, bytes, filename, expected) in [
        (
            "obj-raw",
            &["--arrange", "0", "--orient", "0"][..],
            OBJ,
            "cube.obj",
            OBJ_OUT,
        ),
        (
            "obj-orient-1",
            &["--arrange", "0", "--orient", "1"][..],
            OBJ,
            "cube.obj",
            OBJ_OUT,
        ),
        (
            "obj-orient-2",
            &["--arrange", "0", "--orient", "2"][..],
            OBJ,
            "cube.obj",
            OBJ_OUT,
        ),
        (
            "obj-arrange",
            &["--arrange", "1", "--orient", "0"][..],
            OBJ,
            "cube.obj",
            OBJ_OUT,
        ),
        (
            "obj-default-arrange",
            &["--orient", "0"][..],
            OBJ,
            "cube.obj",
            OBJ_OUT,
        ),
        (
            "obj-unit",
            &["--arrange", "0", "--orient", "0", "--convert-unit"][..],
            OBJ,
            "cube.obj",
            OBJ_OUT,
        ),
        (
            "obj-repair",
            &["--arrange", "0", "--orient", "0", "--repair"][..],
            OBJ,
            "cube.obj",
            OBJ_OUT,
        ),
    ] {
        compare_success(
            &runner,
            label,
            (filename, bytes),
            &case(true, extra, false, false),
            expected,
        );
    }
}

#[test]
fn cli_export_stl_obj_meter_unit_conversion_matches_native() {
    let Some(runner) = runner() else {
        return;
    };
    let tiny = scale_obj(OBJ, 0.001);
    compare_success(
        &runner,
        "obj-meter-unit",
        ("tiny.obj", &tiny),
        &case(
            true,
            &["--arrange", "0", "--orient", "0", "--convert-unit"],
            false,
            false,
        ),
        &["out/result.json", "out/stl/obj_1_tiny.obj.stl"],
    );
}

#[test]
fn cli_export_stls_obj_and_slice_route_match_native() {
    let Some(runner) = runner() else {
        return;
    };
    compare_success(
        &runner,
        "obj-plural",
        ("cube.obj", OBJ),
        &case(true, &["--arrange", "0", "--orient", "0"], true, false),
        OBJ_PLURAL,
    );
    for (label, extra) in [
        ("obj-slice-raw", &["--arrange", "0", "--orient", "0"][..]),
        ("obj-slice-orient", &["--arrange", "0", "--orient", "1"][..]),
        (
            "obj-slice-arrange",
            &["--arrange", "1", "--orient", "0"][..],
        ),
        (
            "obj-slice-unit",
            &["--arrange", "0", "--orient", "0", "--convert-unit"][..],
        ),
    ] {
        compare_success(
            &runner,
            label,
            ("cube.obj", OBJ),
            &case(true, extra, false, true),
            OBJ_OUT,
        );
    }
}

#[test]
fn cli_export_stl_amf_named_and_shifted_match_native() {
    let Some(runner) = runner() else {
        return;
    };
    for (label, filename, bytes, extra) in [
        (
            "amf-named-raw",
            "named.amf",
            AMF_NAMED,
            &["--arrange", "0", "--orient", "0"][..],
        ),
        (
            "amf-named-orient",
            "named.amf",
            AMF_NAMED,
            &["--arrange", "0", "--orient", "1"][..],
        ),
        (
            "amf-named-arrange",
            "named.amf",
            AMF_NAMED,
            &["--arrange", "1", "--orient", "0"][..],
        ),
        (
            "amf-named-unit",
            "named.amf",
            AMF_NAMED,
            &["--arrange", "0", "--orient", "0", "--convert-unit"][..],
        ),
        (
            "amf-named-repair",
            "named.amf",
            AMF_NAMED,
            &["--arrange", "0", "--orient", "0", "--repair"][..],
        ),
        (
            "amf-shifted-raw",
            "shifted.amf",
            AMF_SHIFTED,
            &["--arrange", "0", "--orient", "0"][..],
        ),
        (
            "amf-shifted-orient",
            "shifted.amf",
            AMF_SHIFTED,
            &["--arrange", "0", "--orient", "1"][..],
        ),
    ] {
        compare_success(
            &runner,
            label,
            (filename, bytes),
            &case(true, extra, false, false),
            AMF_OUT,
        );
    }
}

#[test]
fn cli_export_stl_amf_meter_unit_conversion_matches_native() {
    let Some(runner) = runner() else {
        return;
    };
    let tiny = scale_amf(AMF_NAMED, 0.001);
    compare_success(
        &runner,
        "amf-meter-unit",
        ("tiny.amf", &tiny),
        &case(
            true,
            &["--arrange", "0", "--orient", "0", "--convert-unit"],
            false,
            false,
        ),
        &["out/result.json", "out/stl/obj_1_Probe Cube.stl"],
    );
}

#[test]
fn cli_export_stl_amf_unnamed_matches_native() {
    let Some(runner) = runner() else {
        return;
    };
    for (label, extra) in [
        ("amf-unnamed-raw", &["--arrange", "0", "--orient", "0"][..]),
        (
            "amf-unnamed-orient",
            &["--arrange", "0", "--orient", "1"][..],
        ),
        (
            "amf-unnamed-arrange",
            &["--arrange", "1", "--orient", "0"][..],
        ),
        (
            "amf-unnamed-unit",
            &["--arrange", "0", "--orient", "0", "--convert-unit"][..],
        ),
    ] {
        let (native, ares) = compare_success(
            &runner,
            label,
            ("cube.amf", AMF_UNNAMED),
            &case(true, extra, false, false),
            &["out/result.json"],
        );
        assert_unnamed_warning(&runner, label, "cube.amf", 1, &[&native, &ares]);
        for side in [&native, &ares] {
            assert_eq!(fs::read_dir(side.dir.join("out/stl")).unwrap().count(), 0);
        }
    }
}

#[test]
fn cli_export_stls_amf_multi_and_plural_match_native() {
    let Some(runner) = runner() else {
        return;
    };
    let (native, ares) = compare_success(
        &runner,
        "amf-multi",
        ("multi.amf", AMF_MULTI),
        &case(true, &["--arrange", "0", "--orient", "0"], false, false),
        &["out/result.json", "out/stl/obj_2_Two.stl"],
    );
    assert_unnamed_warning(&runner, "amf-multi", "multi.amf", 1, &[&native, &ares]);
    compare_success(
        &runner,
        "amf-plural",
        ("named.amf", AMF_NAMED),
        &case(true, &["--arrange", "0", "--orient", "0"], true, false),
        AMF_PLURAL,
    );
    compare_success(
        &runner,
        "amf-slice-raw",
        ("named.amf", AMF_NAMED),
        &case(true, &["--arrange", "0", "--orient", "0"], false, true),
        AMF_OUT,
    );
}
