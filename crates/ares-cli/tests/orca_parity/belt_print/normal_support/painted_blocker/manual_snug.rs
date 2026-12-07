use super::{
    SnugPaint, extract_extrusions, manual_snug_project, matches_reference, native_slice, reference,
};
use crate::golden::{GeneratorKind, first_difference, normalize_one_generator_line};

#[test]
fn prints_manual_snug_without_support_with_painted_blocker_only_on_belt() {
    let Some(runner) = reference() else { return };
    let work = runner.work_dir().join("belt-manual-snug-painted-blocker");
    let native = native_slice(&runner, &work, &manual_snug_project(SnugPaint::Blocker));
    let support = extract_extrusions(&native);
    assert!(support.base.is_empty() && support.interface.is_empty());
    matches_reference(&native, &work);
}

#[test]
fn prints_manual_snug_with_painted_enforcer_and_blocker_on_belt() {
    let Some(runner) = reference() else { return };
    let control_work = runner.work_dir().join("belt-manual-snug-native-enforcer");
    let control = native_slice(
        &runner,
        &control_work,
        &manual_snug_project(SnugPaint::Enforcer),
    );
    let work = runner.work_dir().join("belt-manual-snug-mixed-paint");
    let native = native_slice(&runner, &work, &manual_snug_project(SnugPaint::Mixed));
    let support = extract_extrusions(&native);
    assert!(!support.base.is_empty() && !support.interface.is_empty());
    let normalize =
        |gcode: &str| normalize_one_generator_line(gcode.as_bytes(), GeneratorKind::Orca).unwrap();
    if let Some(diff) = first_difference(&normalize(&control), &normalize(&native)) {
        panic!("the blocker should not change Native enforcer-only Manual Snug: {diff}; {work:?}");
    }
    matches_reference(&native, &work);
}
