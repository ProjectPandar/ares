mod attachment;
mod fixture;

use std::{cell::Cell, rc::Rc};

use ares_core::SlicerContext;

#[tokio::test]
async fn selected_starter_appends_comment_with_default() {
    assert_comment("default", None, b"; ares-rust-starter tag=1\n").await;
}

#[tokio::test]
async fn selected_starter_appends_comment_with_print_override() {
    assert_comment("override", Some(7), b"; ares-rust-starter tag=7\n").await;
}

async fn assert_comment(case: &str, tag: Option<i64>, comment: &[u8]) {
    let project = fixture::project(true, tag);
    let unattached = fixture::export(&project, SlicerContext::new(0)).await;
    let called = Rc::new(Cell::new(false));
    let mut session = attachment::session(Rc::clone(&called));
    let selected = fixture::export(
        &project,
        SlicerContext::new(0).with_plugin_session(&mut session),
    )
    .await;
    fixture::retain(case, "project.3mf", &project);
    fixture::retain(case, "unattached.gcode", &unattached);
    fixture::retain(case, "selected.gcode", &selected);
    assert!(called.get(), "the selected final G-code callback ran");
    let mut expected = unattached;
    if !expected.is_empty() && !expected.ends_with(b"\n") {
        expected.push(b'\n');
    }
    expected.extend_from_slice(comment);
    assert!(
        selected == expected,
        "the starter must append exactly the expected comment to the complete export"
    );
}

#[tokio::test]
async fn unselected_starter_keeps_the_complete_unattached_export() {
    let project = fixture::project(false, Some(7));
    let unattached = fixture::export(&project, SlicerContext::new(0)).await;
    let called = Rc::new(Cell::new(false));
    let mut session = attachment::session(Rc::clone(&called));
    let unselected = fixture::export(
        &project,
        SlicerContext::new(0).with_plugin_session(&mut session),
    )
    .await;
    fixture::retain("unselected", "project.3mf", &project);
    fixture::retain("unselected", "unattached.gcode", &unattached);
    fixture::retain("unselected", "unselected.gcode", &unselected);
    assert!(!called.get(), "an unselected capability must not run");
    assert!(unattached == unselected, "complete export bytes changed");
}
