use crate::{OrcaRunner, runner::native_api_cli::NativeCase};

fn compare(project: &[u8]) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        crate::native_environment::skipped("belt modifiers require Native OrcaSlicer");
        return;
    };
    let case = NativeCase::slice_live_with_selector(&runner, project, "belt-modifier-", "1");
    case.compare(ares_core::GenerationMetadata::deterministic(
        2026, 8, 27, 0, 0, 0,
    ));
}

#[test]
fn keeps_parent_settings_with_an_unused_second_slot() {
    compare(include_bytes!(
        "../../../../../../tests/parity/belt-placement/ir3-v2-modifier-two-slots.3mf"
    ));
}

#[test]
fn applies_wall_override_with_an_unused_second_slot() {
    compare(include_bytes!(
        "../../../../../../tests/parity/belt-placement/ir3-v2-wall-modifier-two-slots.3mf"
    ));
}

#[test]
fn centers_the_seam_with_an_unused_second_slot() {
    compare(include_bytes!(
        "../../../../../../tests/parity/belt-placement/ir3-v2-precise-center-two-slots.3mf"
    ));
}

#[test]
fn centers_the_seam_with_an_unused_first_slot() {
    compare(include_bytes!(
        "../../../../../../tests/parity/belt-placement/precise-center-two-slots-slot2.3mf"
    ));
}

#[test]
fn avoids_the_blocked_zone_for_nearest_seams_with_an_unused_first_slot() {
    compare(include_bytes!(
        "../../../../../../tests/parity/belt-placement/precise-blocked-nearest-two-slots-slot2.3mf"
    ));
}

#[test]
fn copies_keep_parent_settings_with_an_unused_first_slot() {
    compare(include_bytes!(
        "../../../../../../tests/parity/belt-placement/ir3-v2-modifier-copies-slot2.3mf"
    ));
}

#[test]
fn copies_apply_the_modifier_wall_count_with_an_unused_first_slot() {
    compare(include_bytes!(
        "../../../../../../tests/parity/belt-placement/ir3-v2-wall-modifier-copies-slot2.3mf"
    ));
}

#[test]
fn copies_center_the_seam_with_an_unused_first_slot() {
    compare(include_bytes!(
        "../../../../../../tests/parity/belt-placement/ir3-v2-precise-center-copies-slot2.3mf"
    ));
}
