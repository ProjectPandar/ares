use super::{ACROSS, Axis, BLOCKER, Extrusions, counts, fixture_on, rewrite_project, with_volumes};
use crate::object_emission_cases::belt_print::{
    multi_filament::configure_filaments, volumes::placement,
};

#[test]
fn support_blocker_copies_with_unused_slot_match_native() {
    let project = with_volumes(&fixture_on(ACROSS, Axis::X, "0", &[]), &[BLOCKER]);
    let input = rewrite_project(&project, |name, bytes| {
        if name != "Metadata/project_settings.config" {
            return bytes;
        }
        let mut config = serde_json::from_slice(&bytes).unwrap();
        configure_filaments(&mut config, 2);
        serde_json::to_vec(&config).unwrap()
    });
    compare(&input, 2, true);
}

#[test]
fn prints_automatic_grid_support_with_a_blocker() {
    let project = include_bytes!(
        "../../../../../../../tests/parity/belt-placement/ir3-v2-grid-blocker-two-slots.3mf"
    );
    compare(project, 1, true);
}

#[test]
fn prints_automatic_grid_support_without_the_blocker() {
    let project = include_bytes!(
        "../../../../../../../tests/parity/belt-placement/ir3-v2-grid-blocker-plain-two-slots.3mf"
    );
    compare(project, 1, true);
}

#[test]
fn prints_manual_grid_support_under_the_enforcer() {
    let project = include_bytes!(
        "../../../../../../../tests/parity/belt-placement/ir3-v2-grid-enforcer-two-slots.3mf"
    );
    compare(project, 1, true);
}

#[test]
fn omits_manual_grid_support_without_the_enforcer() {
    let project = include_bytes!(
        "../../../../../../../tests/parity/belt-placement/ir3-v2-grid-enforcer-plain-two-slots.3mf"
    );
    compare(project, 1, false);
}

#[test]
fn prints_automatic_grid_support_with_a_blocker_on_both_saved_copies() {
    let project = include_bytes!(
        "../../../../../../../tests/parity/belt-placement/two-placements-grid-blocker-two-slots.3mf"
    );
    compare(project, 2, true);
}

#[test]
fn prints_automatic_grid_support_on_both_copies_without_the_blocker() {
    let project = include_bytes!(
        "../../../../../../../tests/parity/belt-placement/two-placements-grid-blocker-plain-two-slots.3mf"
    );
    compare(project, 2, true);
}

fn compare(project: &[u8], placements: usize, has_support: bool) {
    placement::compare_with_spare_slot(project, "belt-grid-unused-slot-", |native| {
        let copies = counts(native);
        for copy in &copies[..placements] {
            assert!(copy.walls > 0, "missing outer walls: {copies:?}");
            for moves in copy.support {
                assert_eq!(moves > 0, has_support, "support and interface: {copies:?}");
            }
        }
        for copy in &copies[placements..] {
            assert_eq!(*copy, Extrusions::default());
        }
    });
}
