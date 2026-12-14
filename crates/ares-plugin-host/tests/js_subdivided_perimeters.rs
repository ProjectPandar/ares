#![cfg(not(target_arch = "wasm32"))]

#[path = "../../../plugins/subdivided-outer-walls/tests/fixture/mod.rs"]
mod fixture;
mod js_subdivided_attachment;
#[path = "../../../plugins/subdivided-outer-walls/src/lib.rs"]
mod rust_sample;
#[path = "../../../plugins/subdivided-outer-walls/tests/walls/mod.rs"]
mod walls;

use std::{cell::Cell, rc::Rc};

use ares_core::{SlicerContext, plugin::PluginSliceSession};

#[tokio::test]
async fn js_subdivided_outer_walls_match_the_rust_sample_on_the_same_project() {
    let project = fixture::project(true);
    let untouched = fixture::export(&project, SlicerContext::new(0)).await;
    let mut rust_session = PluginSliceSession::new(vec![rust_sample::capability()]);
    let rust = fixture::export(
        &project,
        SlicerContext::new(0).with_plugin_session(&mut rust_session),
    )
    .await;
    let called = Rc::new(Cell::new(false));
    let mut js_session = js_subdivided_attachment::session(Rc::clone(&called));
    let js = fixture::export(
        &project,
        SlicerContext::new(0).with_plugin_session(&mut js_session),
    )
    .await;

    fixture::retain("selected.3mf", &project);
    fixture::retain("selected-unattached.gcode", &untouched);
    fixture::retain("rust-selected.gcode", &rust);
    fixture::retain("js-selected.gcode", &js);
    assert!(called.get(), "the selected JavaScript capability ran");
    walls::verify(&untouched, &rust);
    walls::verify(&untouched, &js);
    assert!(
        js == rust,
        "JavaScript output differs from the Rust subdivided outer walls sample"
    );
}

#[tokio::test]
async fn unselected_js_subdivided_outer_walls_keep_the_complete_unattached_export() {
    let project = fixture::project(false);
    let untouched = fixture::export(&project, SlicerContext::new(0)).await;
    let called = Rc::new(Cell::new(false));
    let mut js_session = js_subdivided_attachment::session(Rc::clone(&called));
    let unselected = fixture::export(
        &project,
        SlicerContext::new(0).with_plugin_session(&mut js_session),
    )
    .await;

    fixture::retain("unattached.3mf", &project);
    fixture::retain("unattached.gcode", &untouched);
    fixture::retain("unselected.gcode", &unselected);
    assert!(
        !called.get(),
        "the unselected JavaScript capability must not run"
    );
    assert!(
        unselected == untouched,
        "attachment changed unselected export bytes"
    );
}
