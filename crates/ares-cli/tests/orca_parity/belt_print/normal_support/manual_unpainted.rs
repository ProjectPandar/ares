use super::{
    Axis, extract_extrusions, fixture, fixture_on, matches_reference, native_slice, reference,
};
use std::path::Path;

const ACROSS: &[u8] = include_bytes!("../../../../../../tests/parity/belt-placement/across.3mf");
const ALONG: &[u8] = include_bytes!("../../../../../../tests/parity/belt-placement/along.3mf");

#[test]
fn prints_manual_default_support_without_paint_on_belt_copies() {
    manual_copies(ACROSS, "default");
}

#[test]
fn prints_manual_grid_support_without_paint_on_belt_copies() {
    manual_copies(ACROSS, "grid");
}

#[test]
fn prints_manual_snug_support_without_paint_on_belt_copies() {
    manual_copies(ACROSS, "snug");
}

#[test]
fn prints_manual_default_support_without_paint_along_the_belt() {
    manual_copies(ALONG, "default");
}

#[test]
fn prints_manual_snug_support_without_paint_along_the_belt() {
    manual_copies(ALONG, "snug");
}

#[test]
fn prints_manual_default_support_without_paint_on_a_single_belt_placement() {
    manual_single("default");
}

#[test]
fn prints_manual_grid_support_without_paint_on_a_single_belt_placement() {
    manual_single("grid");
}

#[test]
fn prints_manual_snug_support_without_paint_on_a_single_belt_placement() {
    manual_single("snug");
}

fn manual_copies(input: &[u8], style: &str) {
    let Some(runner) = reference() else { return };
    let work = runner.work_dir();
    let edits = [("support_type", "normal(manual)"), ("support_style", style)];
    let native = native_slice(&runner, work, &fixture_on(input, Axis::X, "0", &edits));
    assert_no_support(&native, work);
    matches_reference(&native, work);
}

fn manual_single(style: &str) {
    let Some(runner) = reference() else { return };
    let work = runner.work_dir();
    let edits = [("support_type", "normal(manual)"), ("support_style", style)];
    let native = native_slice(&runner, work, &fixture(Axis::X, "0", &edits));
    assert_no_support(&native, work);
    matches_reference(&native, work);
}

fn assert_no_support(gcode: &str, work: &Path) {
    let extrusions = extract_extrusions(gcode);
    assert!(
        extrusions.base.is_empty() && extrusions.interface.is_empty(),
        "manual support without paint must not print support in {work:?}"
    );
}
