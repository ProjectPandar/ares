//! Live `PlaterSession` slicing after clipboard paste, cut-paste and clone on projects whose
//! `<component>` transform carries a non-zero offset (`Model.cpp:649-670`,
//! `Format/bbs_3mf.cpp:2337-2358`).
//!
//! Failure modes checked:
//! 1. `copy_objects` + `paste_objects` leaves stale `mesh_preparation` component/init shift on
//!    the appended clone, so `selected_import_objects` double-applies the Z offset and rejects
//!    with an empty first layer.
//! 2. `cut_objects` + `paste_objects` fails live slicing on the sole pasted object for the same
//!    reason.
//! 3. `clone_objects` (with arrange) fails live slicing or diverges from slicing the saved 3MF.

use ares_core::{
    ConfigOverrides, GenerationMetadata, PlaterSession, PlaterSlice, SlicerContext,
    slice_plater_plate,
};

use super::*;

const COMPONENT_OFFSET_PROJECT: &[u8] =
    include_bytes!("../../../../tests/parity/mixed-filament-runtime/painted-gradient.3mf");

fn slice_live(session: &mut PlaterSession) -> Vec<u8> {
    tokio::runtime::Builder::new_current_thread()
        .build()
        .unwrap()
        .block_on(slice_plater_plate(
            session,
            PlaterSlice {
                plate: Some(1),
                overrides: &ConfigOverrides::default(),
                validate_print: true,
            },
            GenerationMetadata::default(),
            SlicerContext::new(0),
        ))
        .expect("live plater session should slice cleanly")
        .gcode
}

fn assert_live_matches_saved(session: &mut PlaterSession) {
    let saved = session.save_project(&ConfigOverrides::default()).unwrap();
    let mut reloaded = PlaterSession::load(saved).unwrap();
    let live = slice_live(session);
    let from_saved = slice_live(&mut reloaded);
    assert_eq!(
        live, from_saved,
        "live session slice must match slicing the saved project"
    );
}

#[test]
fn copy_and_paste_of_component_offset_project_slices_live_like_saved() {
    let mut session = load(COMPONENT_OFFSET_PROJECT);
    let mut clipboard = Clipboard::default();
    session.copy_objects(&[(0, 0)], &mut clipboard).unwrap();
    session.paste_objects(&clipboard).unwrap();
    assert_live_matches_saved(&mut session);
}

#[test]
fn cut_and_paste_of_component_offset_project_slices_live_like_saved() {
    let mut session = load(COMPONENT_OFFSET_PROJECT);
    let mut clipboard = Clipboard::default();
    session.cut_objects(&[(0, 0)], &mut clipboard).unwrap();
    session.paste_objects(&clipboard).unwrap();
    assert_live_matches_saved(&mut session);
}

#[test]
fn clone_and_arrange_of_component_offset_project_slices_live_like_saved() {
    let mut session = load(COMPONENT_OFFSET_PROJECT);
    let mut clipboard = Clipboard::default();
    let arrange = session.default_arrange_settings();
    session
        .clone_objects(&[(0, 0)], 1, Some(arrange), &mut clipboard)
        .unwrap();
    assert_live_matches_saved(&mut session);
}
