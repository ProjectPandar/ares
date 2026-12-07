#![cfg(target_os = "linux")]

use super::{
    SnugPaint, extract_extrusions, matches_reference, native_slice, paint_snug, reference,
    tree_project,
};
use crate::native_wall_clock::result_comparison_bytes;
use std::{fs, path::Path};

#[test]
fn prints_unpainted_organic_support_on_a_belt() {
    compare_control("belt-organic-no-paint", None);
}

#[test]
fn prints_organic_support_with_one_painted_blocker_on_a_belt() {
    compare_control("belt-organic-one-blocker", Some(SnugPaint::Blocker));
}

#[test]
fn prints_organic_support_with_a_painted_enforcer_on_a_belt() {
    compare_enforcer("belt-organic-enforcer", SnugPaint::Enforcer, None);
}

#[test]
fn prints_organic_support_with_enforcer_and_blocker_paint_on_a_belt() {
    compare_enforcer(
        "belt-organic-mixed",
        SnugPaint::Mixed,
        Some(SnugPaint::Blocker),
    );
}

fn compare_control(name: &str, paint: Option<SnugPaint>) {
    let Some(runner) = reference() else { return };
    let work = runner.work_dir().join(name);
    let native = native_slice(&runner, &work, &organic_project(paint));
    assert!(!extract_extrusions(&native).base.is_empty(), "{work:?}");
    compare_outputs(&native, &work);
}

fn compare_enforcer(name: &str, paint: SnugPaint, control: Option<SnugPaint>) {
    let Some(runner) = reference() else { return };
    let work = runner.work_dir().join(name);
    let native = native_slice(&runner, &work, &organic_project(Some(paint)));
    let control_work = runner.work_dir().join(format!("{name}-without-enforcer"));
    let control = native_slice(&runner, &control_work, &organic_project(control));
    let support = extract_extrusions(&native);
    let control_support = extract_extrusions(&control);
    assert!(
        !support.base.is_empty() && !control_support.base.is_empty(),
        "expected reference support in {work:?} and {control_work:?}"
    );
    assert!(
        support
            .base
            .iter()
            .map(|(_, motion)| motion)
            .ne(control_support.base.iter().map(|(_, motion)| motion)),
        "the enforcer must change Native support motion at {work:?}"
    );
    compare_outputs(&native, &work);
}

fn organic_project(paint: Option<SnugPaint>) -> Vec<u8> {
    let project = tree_project("organic");
    match paint {
        Some(paint) => paint_snug(&project, paint),
        None => project,
    }
}

fn compare_outputs(native: &str, work: &Path) {
    matches_reference(native, work);
    let native_result = fs::read(work.join("native/result.json")).unwrap();
    let ares_result = fs::read(work.join("out/result.json")).unwrap();
    assert!(
        result_comparison_bytes(&native_result) == result_comparison_bytes(&ares_result),
        "result.json differs at {work:?}"
    );
}
