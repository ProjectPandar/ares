//! Saved sliced plate bounds from the closed post-EFC bottom outline
//! (`Brim.cpp:96-102,152-158,963-984`; `Print.cpp:3197-3221`).

use super::saved_plate_bbox::{assert_sliced_match, write_resaved_input};
use crate::OrcaRunner;

fn assert_resaved_fixture_matches(
    runner: &OrcaRunner,
    label: &str,
    fixture: &[u8],
    expected_members: usize,
) {
    let root = runner.work_dir();
    let input = write_resaved_input(runner, root, label, fixture);
    assert_sliced_match(runner, root, label, &input, expected_members);
}

#[test]
fn cli_saved_sliced_3mf_painted_efc_plate_bbox_matches_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let fixture = include_bytes!(
        "../../../../../tests/parity/validation/brim_support_and_painted_ears/painted-efc.3mf"
    );
    assert_resaved_fixture_matches(&runner, "plate-bbox-painted-efc", fixture, 14);
}

#[test]
fn cli_saved_sliced_3mf_inner_efc_outline_plate_bbox_matches_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let fixture = include_bytes!(
        "../../../../../tests/parity/brim-consumes-efc-region-polygons/inner-efc0p3-outline1.3mf"
    );
    assert_resaved_fixture_matches(&runner, "plate-bbox-inner-efc-outline", fixture, 13);
}

#[test]
fn cli_saved_sliced_3mf_painted_efc_outline_flag_off_control_matches_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let fixture = include_bytes!(
        "../../../../../tests/parity/validation/brim_support_and_painted_ears/painted-efc-control.3mf"
    );
    assert_resaved_fixture_matches(&runner, "plate-bbox-painted-efc-control", fixture, 14);
}

#[test]
fn cli_saved_sliced_3mf_inner_efc_zero_compensation_control_matches_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let fixture = include_bytes!(
        "../../../../../tests/parity/brim-consumes-efc-region-polygons/inner-efc0-outline1.3mf"
    );
    assert_resaved_fixture_matches(&runner, "plate-bbox-inner-efc-zero", fixture, 13);
}

#[test]
fn cli_saved_sliced_3mf_outer_efc_outline_control_matches_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let fixture = include_bytes!(
        "../../../../../tests/parity/brim-consumes-efc-region-polygons/outer-efc0p3-outline1.3mf"
    );
    assert_resaved_fixture_matches(&runner, "plate-bbox-outer-efc-outline", fixture, 13);
}

#[test]
fn cli_saved_sliced_3mf_outer_inner_efc_outline_control_matches_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let fixture = include_bytes!(
        "../../../../../tests/parity/brim-consumes-efc-region-polygons/both-efc0p3-outline1.3mf"
    );
    assert_resaved_fixture_matches(&runner, "plate-bbox-outer-inner-efc", fixture, 13);
}

#[test]
fn cli_saved_sliced_3mf_brim_ears_efc_outline_control_matches_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let fixture = include_bytes!(
        "../../../../../tests/parity/brim-ears-consumes-efc-outline/ears-efc0p3-outline1.3mf"
    );
    assert_resaved_fixture_matches(&runner, "plate-bbox-ears-efc-outline", fixture, 15);
}

#[test]
fn cli_saved_sliced_3mf_auto_brim_efc_outline_control_matches_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let fixture = include_bytes!(
        "../../../../../tests/parity/auto-brim-efc-clipped-groups/auto-efc0p3-outline1.3mf"
    );
    assert_resaved_fixture_matches(&runner, "plate-bbox-auto-efc-outline", fixture, 13);
}
