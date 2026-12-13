use super::{
    Axis, extract_extrusions, fixture, fixture_on, matches_reference, native_slice, reference,
};
use crate::object_emission_cases::belt_print::volumes::{Volume, with_volumes};
use std::path::Path;

const OVERRIDES: &[(&str, &str)] = &[("wall_loops", "4"), ("sparse_infill_density", "40%")];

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

#[test]
fn prints_a_modifier_volume_with_manual_support_on_a_single_belt_placement() {
    let Some(runner) = reference() else { return };
    let work = runner.work_dir();
    let input = fixture(Axis::X, "0", &[("support_type", "normal(manual)")]);
    let control_work = work.join("modifier-manual-control");
    let control = native_slice(&runner, &control_work, &input);
    let filament_used = |gcode: &str| {
        gcode
            .lines()
            .find(|line| line.starts_with("; filament used [mm]"))
            .unwrap()
            .to_owned()
    };
    for (name, offset, options) in [
        ("modifier-manual-overrides", [6.0, -14.0, -1.0], OVERRIDES),
        ("modifier-manual-plain", [6.0, -14.0, -1.0], &[][..]),
        (
            "modifier-manual-partial-overlap",
            [9.0, 0.0, -1.0],
            OVERRIDES,
        ),
    ] {
        let modifier = Volume {
            subtype: "modifier_part",
            scale: [0.7, 2.4, 9.0],
            offset,
            options,
        };
        let annotated = with_volumes(&input, &[modifier]);
        let case_work = work.join(name);
        let native = native_slice(&runner, &case_work, &annotated);
        assert!(
            native.lines().any(|line| line == ";TYPE:Outer wall"),
            "expected walls in {case_work:?}"
        );
        assert_no_support(&native, &case_work);
        if options == OVERRIDES {
            assert_ne!(
                filament_used(&native),
                filament_used(&control),
                "modifier overrides must change the output in {case_work:?}"
            );
        }
        matches_reference(&native, &case_work);
    }
}

fn assert_no_support(gcode: &str, work: &Path) {
    let extrusions = extract_extrusions(gcode);
    assert!(
        extrusions.base.is_empty() && extrusions.interface.is_empty(),
        "manual support without paint must not print support in {work:?}"
    );
}
