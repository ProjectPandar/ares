use super::{
    extract_extrusions, matches_reference, native_slice, paint_underside, reference, tree_project,
};

#[test]
fn prints_unpainted_tree_strong_support_on_one_belt_placement() {
    assert_unpainted_support("strong");
}

#[test]
fn painted_blockers_reduce_tree_strong_support_on_one_belt_placement() {
    assert_blockers_reduce_support("strong");
}

#[test]
fn prints_unpainted_tree_hybrid_support_on_one_belt_placement() {
    assert_unpainted_support("hybrid");
}

#[test]
fn painted_blockers_reduce_tree_hybrid_support_on_one_belt_placement() {
    assert_blockers_reduce_support("hybrid");
}

pub(super) fn assert_unpainted_support(style: &str) {
    let Some(runner) = reference() else { return };
    let work = runner
        .work_dir()
        .join(format!("belt-tree-{style}-unpainted"));
    let native = native_slice(&runner, &work, &tree_project(&format!("tree_{style}")));
    let support = extract_extrusions(&native);
    assert!(!support.base.is_empty() && !support.interface.is_empty());
    matches_reference(&native, &work);
}

pub(super) fn assert_blockers_reduce_support(style: &str) {
    let Some(runner) = reference() else { return };
    let project = tree_project(&format!("tree_{style}"));
    let control_work = runner
        .work_dir()
        .join(format!("belt-tree-{style}-native-control"));
    let control = native_slice(&runner, &control_work, &project);
    let before = extract_extrusions(&control);

    let work = runner
        .work_dir()
        .join(format!("belt-tree-{style}-painted-blockers"));
    let painted = native_slice(&runner, &work, &paint_underside(&project));
    let after = extract_extrusions(&painted);
    for (role, before, after) in [
        ("base", before.base.len(), after.base.len()),
        ("interface", before.interface.len(), after.interface.len()),
    ] {
        assert!(
            after > 0 && after < before,
            "painted blockers should reduce Native tree {style} {role}: {before} -> {after} at {work:?}"
        );
    }
    matches_reference(&painted, &work);
}
