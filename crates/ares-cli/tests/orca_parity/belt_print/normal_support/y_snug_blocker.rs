use super::{
    Axis, extract_extrusions, fixture, matches_reference, native_slice, reference,
    y_grid_blocker::paint_blocker,
};

const SETTINGS: &[(&str, &str)] = &[
    ("support_style", "snug"),
    ("brim_type", "no_brim"),
    ("raft_layers", "0"),
];

#[test]
fn painted_blocker_changes_snug_support_on_a_y_tilted_belt() {
    compare_snug_blocker("0");
}

#[test]
fn prints_snug_blocker_with_one_enforced_layer_on_y_belt() {
    compare_snug_blocker("1");
}

#[test]
fn prints_snug_blocker_with_two_enforced_layers_on_y_belt() {
    compare_snug_blocker("2");
}

fn compare_snug_blocker(layers: &str) {
    let Some(runner) = reference() else { return };
    let project = snug_project(Axis::Y, layers);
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
    let outputs = ["0", "1", "2"].map(|layers| {
        let work = runner
            .work_dir()
            .join(format!("belt-y-snug-unpainted-{layers}"));
        let native = native_slice(&runner, &work, &snug_project(Axis::Y, layers));
        (work, native)
    });
    for (work, native) in outputs {
        matches_reference(&native, &work);
    }
}

fn snug_project(axis: Axis, layers: &str) -> Vec<u8> {
    let settings = [SETTINGS, &[("enforce_support_layers", layers)]].concat();
    fixture(axis, "0", &settings)
}

#[test]
fn prints_one_snug_blocker_on_an_x_tilted_belt() {
    let Some(runner) = reference() else { return };
    let work = runner.work_dir().join("belt-x-snug-blocker");
    let project = paint_blocker(&snug_project(Axis::X, "0"));
    let native = native_slice(&runner, &work, &project);
    matches_reference(&native, &work);
}
