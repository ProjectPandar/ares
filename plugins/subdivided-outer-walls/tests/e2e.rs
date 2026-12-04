mod attachment;
mod fixture;
mod walls;

use std::{cell::Cell, rc::Rc};

use ares_core::SlicerContext;

#[tokio::test]
async fn outer_walls_print_two_half_height_passes_within_each_later_layer() {
    let project = fixture::project(true);
    let base = fixture::export(&project, SlicerContext::new(0)).await;
    let called = Rc::new(Cell::new(false));
    let mut session = attachment::session(Rc::clone(&called));
    let edited = fixture::export(
        &project,
        SlicerContext::new(0).with_plugin_session(&mut session),
    )
    .await;
    fixture::retain("selected.3mf", &project);
    fixture::retain("selected-unattached.gcode", &base);
    fixture::retain("selected.gcode", &edited);
    assert!(called.get(), "the selected capability ran on the prism");
    walls::verify(&base, &edited);
}

#[tokio::test]
async fn unselected_capability_keeps_the_complete_unattached_export() {
    let project = fixture::project(false);
    let unattached = fixture::export(&project, SlicerContext::new(0)).await;
    let called = Rc::new(Cell::new(false));
    let mut session = attachment::session(Rc::clone(&called));
    let unselected = fixture::export(
        &project,
        SlicerContext::new(0).with_plugin_session(&mut session),
    )
    .await;
    fixture::retain("unattached.3mf", &project);
    fixture::retain("unattached.gcode", &unattached);
    fixture::retain("unselected.gcode", &unselected);
    assert!(!called.get(), "an unselected capability must not run");
    assert!(unattached == unselected, "complete export bytes changed");
}
