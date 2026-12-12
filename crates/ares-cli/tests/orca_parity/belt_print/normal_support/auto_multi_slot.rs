#[test]
fn prints_automatic_grid_support_for_belt_copies_with_two_slots() {
    compare(
        "belt-automatic-grid-support-two-placements-two-slots",
        include_bytes!(
            "../../../../../../tests/parity/belt-placement/ir3-v2-two-placements-grid-support-two-slots.3mf"
        ),
    );
}

#[test]
fn prints_automatic_default_support_for_belt_copies_with_two_slots() {
    compare(
        "belt-automatic-default-support-two-placements-two-slots",
        include_bytes!(
            "../../../../../../tests/parity/belt-placement/ir3-v2-two-placements-default-support-two-slots.3mf"
        ),
    );
}

fn compare(name: &str, fixture: &[u8]) {
    super::super::compare_project_with_native(name, fixture.to_vec(), |native| {
        assert!(
            native.lines().any(|line| line.starts_with(";TYPE:Support")),
            "expected support extrusion in the reference output for {name}"
        );
    });
}
