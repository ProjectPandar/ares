use std::fs;

use super::saved_project_helpers::{
    Case, SAVED, SAVED_CUT, SAVED_EMPTY, SAVED_UNNAMED, SAVED_UNNAMED_OBJ, compare_success,
    compare_unnamed, run_pair, runner, scale_saved_vertices,
};

const SINGLE: &[&str] = &["out/result.json", "out/stl/obj_1_cube10.stl"];
const PLURAL: &[&str] = &["out/plurals/obj_1_cube10.stl", "out/result.json"];
const EMPTY_MESSAGE: &str = "The supplied file couldn't be read because it's empty.";

fn case(
    with_presets: bool,
    extra: &'static [&'static str],
    plural: bool,
    slice_route: bool,
) -> Case {
    Case {
        with_presets,
        extra,
        plural,
        slice_route,
    }
}

#[test]
fn cli_export_stl_saved_empty_project_matches_native_error() {
    let Some(runner) = runner() else {
        return;
    };
    for (label, extra) in [
        ("saved-empty-raw", &["--arrange", "0", "--orient", "0"][..]),
        (
            "saved-empty-orient",
            &["--arrange", "0", "--orient", "1"][..],
        ),
    ] {
        let (native, ares) = run_pair(
            &runner,
            label,
            SAVED_EMPTY,
            &case(true, extra, false, false),
        );
        let expected_code = if cfg!(unix) { 250 } else { -6 };
        assert_eq!(native.code, Some(expected_code), "{label}");
        assert_eq!(ares.code, native.code, "{label}");
        let resolved = runner.work_dir().join("input.3mf");
        let expected = format!("{}: {EMPTY_MESSAGE}\n", resolved.display());
        assert_eq!(native.stderr, expected.as_bytes(), "{label}");
        assert_eq!(ares.stderr, native.stderr, "{label}");
        assert_eq!(ares.stdout, native.stdout, "{label}");
        assert_eq!(
            native.stdout, b"run found error, return -6, exit...\n",
            "{label}"
        );
        assert!(native.files.is_empty(), "{label}");
        assert!(ares.files.is_empty(), "{label}");
        assert!(!native.dir.join("out").exists(), "{label}");
        assert!(!ares.dir.join("out").exists(), "{label}");
    }
}

#[test]
fn cli_export_stl_saved_unnamed_object_matches_native() {
    let Some(runner) = runner() else {
        return;
    };
    compare_unnamed(
        &runner,
        "saved-unnamed-raw",
        SAVED_UNNAMED,
        &["--arrange", "0", "--orient", "0"],
        true,
    );
}

#[test]
fn cli_export_stl_saved_unnamed_object_orient_matches_native() {
    let Some(runner) = runner() else {
        return;
    };
    compare_unnamed(
        &runner,
        "saved-unnamed-orient",
        SAVED_UNNAMED,
        &["--arrange", "0", "--orient", "1"],
        false,
    );
}

#[test]
fn cli_export_stl_saved_unnamed_object_model_settings_matches_native() {
    let Some(runner) = runner() else {
        return;
    };
    compare_unnamed(
        &runner,
        "saved-unnamed-obj-raw",
        SAVED_UNNAMED_OBJ,
        &["--arrange", "0", "--orient", "0"],
        true,
    );
}

#[test]
fn cli_export_stl_saved_project_orient_1_matches_native() {
    let Some(runner) = runner() else {
        return;
    };
    compare_success(
        &runner,
        "saved-orient-1",
        SAVED,
        &case(true, &["--arrange", "0", "--orient", "1"], false, false),
        SINGLE,
    );
}

#[test]
fn cli_export_stl_saved_project_orient_2_matches_native() {
    let Some(runner) = runner() else {
        return;
    };
    compare_success(
        &runner,
        "saved-orient-2",
        SAVED,
        &case(true, &["--arrange", "0", "--orient", "2"], false, false),
        SINGLE,
    );
}

#[test]
fn cli_export_stl_saved_project_forced_arrange_matches_native() {
    let Some(runner) = runner() else {
        return;
    };
    compare_success(
        &runner,
        "saved-arrange",
        SAVED,
        &case(true, &["--arrange", "1", "--orient", "0"], false, false),
        SINGLE,
    );
}

#[test]
fn cli_export_stl_saved_project_default_arrange_matches_native() {
    let Some(runner) = runner() else {
        return;
    };
    compare_success(
        &runner,
        "saved-default-arrange",
        SAVED,
        &case(true, &["--orient", "0"], false, false),
        SINGLE,
    );
}

#[test]
fn cli_export_stl_saved_project_convert_unit_matches_native() {
    let Some(runner) = runner() else {
        return;
    };
    compare_success(
        &runner,
        "saved-unit",
        SAVED,
        &case(
            true,
            &["--arrange", "0", "--orient", "0", "--convert-unit"],
            false,
            false,
        ),
        SINGLE,
    );
}

#[test]
fn cli_export_stl_saved_project_convert_unit_scales_meter_mesh_matches_native() {
    let Some(runner) = runner() else {
        return;
    };
    let meters = scale_saved_vertices(SAVED, 0.001);
    let converted = case(
        true,
        &["--arrange", "0", "--orient", "0", "--convert-unit"],
        false,
        false,
    );
    let plain = case(true, &["--arrange", "0", "--orient", "0"], false, false);
    let (converted_native, _) =
        compare_success(&runner, "saved-unit-meter-on", &meters, &converted, SINGLE);
    let (plain_native, _) =
        compare_success(&runner, "saved-unit-meter-off", &meters, &plain, SINGLE);
    let converted_bytes = fs::read(converted_native.dir.join("out/stl/obj_1_cube10.stl")).unwrap();
    let plain_bytes = fs::read(plain_native.dir.join("out/stl/obj_1_cube10.stl")).unwrap();
    assert_ne!(converted_bytes, plain_bytes);
}

#[test]
fn cli_export_stl_saved_project_cut_information_matches_native() {
    let Some(runner) = runner() else {
        return;
    };
    compare_success(
        &runner,
        "saved-cut",
        SAVED_CUT,
        &case(true, &["--arrange", "0", "--orient", "0"], false, false),
        SINGLE,
    );
}

#[test]
fn cli_export_stl_saved_project_cut_information_arrange_matches_native() {
    let Some(runner) = runner() else {
        return;
    };
    compare_success(
        &runner,
        "saved-cut-arrange",
        SAVED_CUT,
        &case(true, &["--arrange", "1", "--orient", "0"], false, false),
        SINGLE,
    );
}

#[test]
fn cli_export_stl_saved_project_repair_matches_native() {
    let Some(runner) = runner() else {
        return;
    };
    compare_success(
        &runner,
        "saved-repair",
        SAVED,
        &case(
            true,
            &["--arrange", "0", "--orient", "0", "--repair"],
            false,
            false,
        ),
        SINGLE,
    );
}

#[test]
fn cli_export_stls_saved_project_arrange_without_presets_matches_native() {
    let Some(runner) = runner() else {
        return;
    };
    compare_success(
        &runner,
        "saved-arrange-default-profile",
        SAVED,
        &case(false, &["--arrange", "1", "--orient", "0"], false, false),
        SINGLE,
    );
}

#[test]
fn cli_export_stls_saved_project_forced_arrange_plural_matches_native() {
    let Some(runner) = runner() else {
        return;
    };
    compare_success(
        &runner,
        "saved-arrange-plural",
        SAVED,
        &case(true, &["--arrange", "1", "--orient", "0"], true, false),
        PLURAL,
    );
}

#[test]
fn slice_route_saved_project_orient_and_arrange_match_native() {
    let Some(runner) = runner() else {
        return;
    };
    for (label, extra) in [
        (
            "slice-saved-orient",
            &["--arrange", "0", "--orient", "1"][..],
        ),
        (
            "slice-saved-arrange",
            &["--arrange", "1", "--orient", "0"][..],
        ),
    ] {
        compare_success(
            &runner,
            label,
            SAVED,
            &case(true, extra, false, true),
            SINGLE,
        );
    }
}
