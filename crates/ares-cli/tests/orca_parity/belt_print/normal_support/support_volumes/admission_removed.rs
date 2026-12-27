use super::{
    ACROSS, Axis, BLOCKER, DISABLED, ENFORCER, MANUAL, Volume, fixture_on, rejects_project,
    with_volumes,
};
use crate::object_emission_cases::belt_print;

#[test]
fn support_volume_active_modes_match_native() {
    for (name, edits) in [
        ("belt-blocker-manual", MANUAL),
        (
            "belt-blocker-disabled-enforce",
            &[("enable_support", "0"), ("enforce_support_layers", "2")][..],
        ),
        (
            "belt-blocker-brim",
            &[("brim_type", "outer_only"), ("brim_width", "4")][..],
        ),
    ] {
        let input = with_volumes(&fixture_on(ACROSS, Axis::X, "0", edits), &[BLOCKER]);
        belt_print::compare_project_with_native(name, input, |_| {});
    }
    let tree = with_volumes(
        &fixture_on(ACROSS, Axis::X, "0", &[("support_type", "tree(auto)")]),
        &[BLOCKER],
    );
    super::super::tree_grid_style::compare_warning("belt-blocker-tree-auto", tree);
    let raft = with_volumes(
        &fixture_on(ACROSS, Axis::X, "0", &[("raft_layers", "2")]),
        &[BLOCKER],
    );
    rejects_project(None, raft);
}

#[test]
fn support_volumes_mixed_annotations_match_native() {
    let project = fixture_on(ACROSS, Axis::X, "0", DISABLED);
    for (name, other) in [
        ("belt-blocker-enforcer", ENFORCER),
        (
            "belt-blocker-modifier",
            Volume {
                subtype: "modifier_part",
                ..BLOCKER
            },
        ),
        (
            "belt-blocker-normal",
            Volume {
                subtype: "normal_part",
                ..BLOCKER
            },
        ),
    ] {
        belt_print::compare_project_with_native(
            name,
            with_volumes(&project, &[BLOCKER, other]),
            |_| {},
        );
    }
}
