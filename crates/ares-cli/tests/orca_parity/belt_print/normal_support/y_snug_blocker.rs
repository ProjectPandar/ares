use super::{
    Axis, extract_extrusions, fixture, matches_reference, native_slice, reference,
    y_grid_blocker::paint_blocker,
};

const SETTINGS: &[(&str, &str)] = &[
    ("support_style", "snug"),
    ("brim_type", "no_brim"),
    ("raft_layers", "0"),
    ("enforce_support_layers", "0"),
];

#[test]
fn painted_blocker_changes_snug_support_on_a_y_tilted_belt() {
    let Some(runner) = reference() else { return };
    let project = fixture(Axis::Y, "0", SETTINGS);
    let control_work = runner.work_dir().join("belt-y-snug-unpainted");
    let painted_work = runner.work_dir().join("belt-y-snug-blocker");
    let control = native_slice(&runner, &control_work, &project);
    let painted = native_slice(&runner, &painted_work, &paint_blocker(&project));
    let before = extract_extrusions(&control);
    let after = extract_extrusions(&painted);
    for (role, before, after) in [
        ("support", before.base, after.base),
        ("interface", before.interface, after.interface),
    ] {
        assert!(
            !before.is_empty() && !after.is_empty(),
            "expected Native {role} at {painted_work:?}"
        );
        assert!(
            before
                .iter()
                .map(|(_, motion)| motion)
                .ne(after.iter().map(|(_, motion)| motion)),
            "the Native blocker should change {role} motion at {painted_work:?}"
        );
    }
    matches_reference(&painted, &painted_work);
}

#[test]
fn prints_unpainted_snug_support_on_a_y_tilted_belt() {
    let Some(runner) = reference() else { return };
    let work = runner.work_dir().join("belt-y-snug-unpainted");
    let native = native_slice(&runner, &work, &fixture(Axis::Y, "0", SETTINGS));
    matches_reference(&native, &work);
}

#[test]
fn prints_one_snug_blocker_on_an_x_tilted_belt() {
    let Some(runner) = reference() else { return };
    let work = runner.work_dir().join("belt-x-snug-blocker");
    let project = paint_blocker(&fixture(Axis::X, "0", SETTINGS));
    let native = native_slice(&runner, &work, &project);
    matches_reference(&native, &work);
}
