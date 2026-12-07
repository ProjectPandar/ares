use super::super::brim::{OUTER_BRIM, positive_extrusions_for_role};
use super::{
    SnugPaint, extract_extrusions, matches_reference, native_slice, paint_snug, reference,
    single_placement,
};

#[test]
fn prints_outer_brim_with_a_painted_grid_blocker_on_one_belt_placement() {
    let Some(runner) = reference() else { return };
    let project = single_placement(OUTER_BRIM);
    let control_work = runner.work_dir().join("belt-grid-unpainted-native-brim");
    let control = native_slice(&runner, &control_work, &project);
    let work = runner
        .work_dir()
        .join("belt-grid-painted-blocker-outer-brim");
    let native = native_slice(&runner, &work, &paint_snug(&project, SnugPaint::Blocker));
    let support = extract_extrusions(&native);
    assert!(!support.base.is_empty() && !support.interface.is_empty());
    let painted_brim = positive_extrusions_for_role(&native, "Brim");
    let unpainted_brim = positive_extrusions_for_role(&control, "Brim");
    assert!(painted_brim > 0 && unpainted_brim > 0);
    assert_ne!(
        painted_brim, unpainted_brim,
        "the blocker changes Native brim extrusion"
    );
    matches_reference(&native, &work);
}

#[test]
fn prints_a_painted_grid_blocker_without_brim_on_one_belt_placement() {
    let Some(runner) = reference() else { return };
    let work = runner.work_dir().join("belt-grid-painted-blocker-no-brim");
    let project = single_placement(&[("brim_type", "no_brim"), ("brim_width", "0")]);
    let native = native_slice(&runner, &work, &paint_snug(&project, SnugPaint::Blocker));
    let support = extract_extrusions(&native);
    assert!(!support.base.is_empty() && !support.interface.is_empty());
    assert_eq!(positive_extrusions_for_role(&native, "Brim"), 0);
    matches_reference(&native, &work);
}
