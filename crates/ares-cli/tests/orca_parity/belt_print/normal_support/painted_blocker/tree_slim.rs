use super::{
    extract_extrusions, matches_reference, native_slice, paint_underside, reference, tree_project,
};

#[test]
fn prints_unpainted_tree_slim_support_on_one_belt_placement() {
    let Some(runner) = reference() else { return };
    let work = runner.work_dir().join("belt-tree-slim-unpainted");
    let native = native_slice(&runner, &work, &tree_project("tree_slim"));
    let support = extract_extrusions(&native);
    assert!(!support.base.is_empty() && !support.interface.is_empty());
    matches_reference(&native, &work);
}

#[test]
fn painted_blockers_reduce_tree_slim_support_on_one_belt_placement() {
    let Some(runner) = reference() else { return };
    let project = tree_project("tree_slim");
    let control_work = runner.work_dir().join("belt-tree-slim-native-control");
    let control = native_slice(&runner, &control_work, &project);
    let before = extract_extrusions(&control);

    let work = runner.work_dir().join("belt-tree-slim-painted-blockers");
    let painted = native_slice(&runner, &work, &paint_underside(&project));
    let after = extract_extrusions(&painted);
    for (role, before, after) in [
        ("base", before.base.len(), after.base.len()),
        ("interface", before.interface.len(), after.interface.len()),
    ] {
        assert!(
            after > 0 && after < before,
            "painted blockers should reduce Native Tree Slim {role}: {before} -> {after} at {work:?}"
        );
    }
    matches_reference(&painted, &work);
}
