//! `docs/architecture/web-plate-copy-paste.md`. Expected positions are worked out from
//! `Selection.cpp:3293-3362`, `GLCanvas3D.cpp:6240-6304` and the fixture's written-out geometry;
//! the delete-source and cut-both positions come from the `clone-selection` probe's
//! `paste_after_delete` / `paste_after_cut` modes.

use ares_core::{Clipboard, PlaterSession, SliceError};

/// One 50 x 14 x 12 prism at (80, 50, 6): world box x 55..105, y 43..57, z 0..12.
const SINGLE: &[u8] = include_bytes!("../../../tests/parity/planar-cut/clone-single.3mf");
/// One prism with two instances: first instance centre (80, 50), second (200, 80).
const TWO_INSTANCE: &[u8] =
    include_bytes!("../../../tests/parity/planar-cut/clone-two-instance.3mf");
/// The same two instances, the second scaled 3x in Y at the same (80, 50) centre.
const TWO_INSTANCE_SCALED: &[u8] =
    include_bytes!("../../../tests/parity/planar-cut/clone-two-instance-scaled.3mf");
/// Two 50 x 14 x 12 prisms at (80, 50, 6) and (200, 80, 6) on a 270 x 270 Snapmaker bed.
const TWO_OBJECTS: &[u8] =
    include_bytes!("../../../tests/parity/planar-cut/align-front-two-objects.3mf");
/// Ender-3, 220 x 220 bed, height 250: a 19 x 19 x 10 cube at (110, 110, 5).
const NINETEEN: &[u8] = include_bytes!("../../../tests/parity/planar-cut/clone-nineteen.3mf");
/// Ender-3, 220 x 220 bed, height 250: 10 mm cubes at (110, 110, 5) on plate 1 and
/// (374, 110, 5) on plate 2; plate 2's origin is 220 * 1.2 = 264.
const TWO_PLATES: &[u8] =
    include_bytes!("../../../tests/parity/custom-gcode-overview/two-plates.3mf");

fn load(bytes: &[u8]) -> PlaterSession {
    PlaterSession::load(bytes.to_vec()).unwrap()
}

fn offset(session: &PlaterSession, object: usize, instance: usize) -> [f64; 3] {
    let matrix = session
        .instance_transform(object, instance)
        .unwrap()
        .to_column_major();
    [matrix[12], matrix[13], matrix[14]]
}

fn id(session: &PlaterSession, object: usize) -> u32 {
    session.project().objects()[object].id()
}

#[test]
fn group_clone_places_the_whole_group_from_the_source_formula() {
    let mut session = load(TWO_OBJECTS);
    let mut clipboard = Clipboard::default();
    session
        .clone_objects(&[(0, 0), (1, 0)], 1, None, &mut clipboard)
        .unwrap();
    assert_eq!(session.project().objects().len(), 4);
    // bbox_all spans x 55..225 (170) and y 43..87 (44): x >= y, so shift_all = (0, 44).
    // The first object's grid cell at start (80, 50) is the nearest empty cell: (80, 50).
    // Object 0: (0 + 80 + 0, 44 + 50 + 0, 6) = (80, 94, 6).
    assert_eq!(offset(&session, 2, 0), [80.0, 94.0, 6.0]);
    // Object 1: instance_shift = (200, 80) - (80, 50) = (120, 30):
    // (0 + 80 + 120, 44 + 50 + 30, 6) = (200, 124, 6).
    assert_eq!(offset(&session, 3, 0), [200.0, 124.0, 6.0]);
    assert_eq!(offset(&session, 0, 0), [80.0, 50.0, 6.0]);
    assert_eq!(offset(&session, 1, 0), [200.0, 80.0, 6.0]);
    // Both new instances are registered on the current plate.
    assert_eq!(
        session.plates()[0].instances,
        vec![(0, 0), (1, 0), (2, 0), (3, 0)]
    );
    // The clone updated the clipboard: paste pastes the same two objects.
    session.paste_objects(&clipboard).unwrap();
    assert_eq!(session.project().objects().len(), 6);
    // A second paste re-searches the live model, but the first object's start cell is kept
    // because the other instance does not contain it (`GLCanvas3D.cpp:6261-6282`).
    assert_eq!(offset(&session, 4, 0), [80.0, 94.0, 6.0]);
    assert_eq!(offset(&session, 5, 0), [200.0, 124.0, 6.0]);
}

#[test]
fn copy_and_paste_of_one_object_uses_the_single_arm() {
    let mut session = load(SINGLE);
    let mut clipboard = Clipboard::default();
    session.copy_objects(&[(0, 0)], &mut clipboard).unwrap();
    assert_eq!(session.project().objects().len(), 1);
    session.paste_objects(&clipboard).unwrap();
    assert_eq!(session.project().objects().len(), 2);
    // Grid: step 51 x 15 from (80, 50); the source cell is held by both instances, so the
    // nearest free cell is (80, 35) (clone-selection probe clone1).
    assert_eq!(offset(&session, 1, 0), [80.0, 35.0, 6.0]);
    assert_eq!(session.plates()[0].instances, vec![(0, 0), (1, 0)]);
    // Names and geometry copy; ids are fresh.
    assert_eq!(
        session.project().objects()[1].name(),
        session.project().objects()[0].name()
    );
    assert_ne!(id(&session, 1), id(&session, 0));
}

#[test]
fn a_single_object_with_another_present_is_pasted_at_the_start_cell() {
    let mut session = load(TWO_OBJECTS);
    let mut clipboard = Clipboard::default();
    session.copy_objects(&[(0, 0)], &mut clipboard).unwrap();
    session.paste_objects(&clipboard).unwrap();
    // Cell (80, 50) is retained for every instance that does not contain it; the second object
    // at (200, 80) does not contain it, so the start cell (80, 50) is kept and chosen.
    assert_eq!(offset(&session, 2, 0), [80.0, 50.0, 6.0]);
}

#[test]
fn selected_instances_are_copied_cut_and_pasted_alone() {
    let mut session = load(TWO_INSTANCE);
    let mut clipboard = Clipboard::default();
    // Only the second instance is selected: the clipboard snapshot has one instance.
    session.copy_objects(&[(0, 1)], &mut clipboard).unwrap();
    session.cut_objects(&[(0, 1)], &mut clipboard).unwrap();
    assert_eq!(session.project().objects().len(), 1);
    assert_eq!(session.project().objects()[0].instances().len(), 1);
    assert_eq!(offset(&session, 0, 0), [80.0, 50.0, 6.0]);
    session.paste_objects(&clipboard).unwrap();
    assert_eq!(session.project().objects().len(), 2);
    assert_eq!(session.project().objects()[1].instances().len(), 1);
    // The pasted single instance keeps its copy-time offset (200, 80, 6); the live instance
    // at (80, 50, 6) does not hold its start cell.
    assert_eq!(offset(&session, 1, 0), [200.0, 80.0, 6.0]);

    // Cutting every copy of the object removes the object itself.
    let mut both = load(TWO_INSTANCE);
    let mut clipboard = Clipboard::default();
    both.cut_objects(&[(0, 0), (0, 1)], &mut clipboard).unwrap();
    assert!(both.project().objects().is_empty());
    assert!(both.plates()[0].instances.is_empty());
    both.paste_objects(&clipboard).unwrap();
    assert_eq!(both.project().objects().len(), 1);
    assert_eq!(both.project().objects()[0].instances().len(), 2);
}

#[test]
fn delete_selection_removes_only_the_selected_instances() {
    let mut session = load(TWO_INSTANCE);
    session.delete_selection(&[(0, 1, 0)]).unwrap();
    assert_eq!(session.project().objects().len(), 1);
    assert_eq!(session.project().objects()[0].instances().len(), 1);
    assert_eq!(offset(&session, 0, 0), [80.0, 50.0, 6.0]);

    let mut first = load(TWO_INSTANCE);
    first.delete_selection(&[(0, 0, 0)]).unwrap();
    assert_eq!(first.project().objects()[0].instances().len(), 1);
    // The remaining instance moved down one index and keeps its transform.
    assert_eq!(offset(&first, 0, 0), [200.0, 80.0, 6.0]);

    let mut all = load(TWO_INSTANCE);
    all.delete_selection(&[(0, 0, 0), (0, 1, 0)]).unwrap();
    assert!(all.project().objects().is_empty());
    assert!(all.plates()[0].instances.is_empty());
}

#[test]
fn the_clipboard_keeps_its_copy_after_the_source_changes_or_is_deleted() {
    let mut session = load(SINGLE);
    let mut clipboard = Clipboard::default();
    session.copy_objects(&[(0, 0)], &mut clipboard).unwrap();
    // Move the source after the copy; the clipboard still holds the copy-time position.
    session.translate_instance(0, 0, [100.0, 0.0, 0.0]).unwrap();
    session.paste_objects(&clipboard).unwrap();
    assert_eq!(offset(&session, 0, 0), [180.0, 50.0, 6.0]);
    // The start cell is kept because the moved source does not contain it.
    assert_eq!(offset(&session, 1, 0), [80.0, 50.0, 6.0]);

    // Delete the source before pasting into an empty model; the copy is unaffected.
    // Expected displacement from the clone-selection probe's `paste_after_delete` mode.
    let mut deleted = load(SINGLE);
    let mut clipboard = Clipboard::default();
    deleted.copy_objects(&[(0, 0)], &mut clipboard).unwrap();
    deleted.delete_object(0).unwrap();
    deleted.paste_objects(&clipboard).unwrap();
    assert_eq!(deleted.project().objects().len(), 1);
    assert_eq!(offset(&deleted, 0, 0), [80.0, 65.0, 6.0]);
}

#[test]
fn the_clipboard_survives_opening_another_project() {
    let mut clipboard = Clipboard::default();
    {
        let first = load(SINGLE);
        first.copy_objects(&[(0, 0)], &mut clipboard).unwrap();
    }
    // A new loaded project has its own objects; the clipboard from the old session is still set.
    let mut second = load(SINGLE);
    second.paste_objects(&clipboard).unwrap();
    assert_eq!(second.project().objects().len(), 2);
    assert_eq!(offset(&second, 1, 0), [80.0, 35.0, 6.0]);
}

#[test]
fn copy_replaces_the_clipboard_and_sorts_objects_by_model_order() {
    let mut session = load(TWO_OBJECTS);
    let mut clipboard = Clipboard::default();
    // The second object replaces the first in the clipboard.
    session.copy_objects(&[(1, 0)], &mut clipboard).unwrap();
    session.copy_objects(&[(0, 0)], &mut clipboard).unwrap();
    session.paste_objects(&clipboard).unwrap();
    assert_eq!(session.project().objects().len(), 3);
    assert_eq!(offset(&session, 2, 0), [80.0, 50.0, 6.0]);

    // Selection order [1, 0] is sorted to model order [0, 1], so object 0 leads the group.
    let mut sorted = load(TWO_OBJECTS);
    let mut clipboard = Clipboard::default();
    sorted
        .copy_objects(&[(1, 0), (0, 0)], &mut clipboard)
        .unwrap();
    sorted.paste_objects(&clipboard).unwrap();
    assert_eq!(offset(&sorted, 2, 0), [80.0, 94.0, 6.0]);
    assert_eq!(offset(&sorted, 3, 0), [200.0, 124.0, 6.0]);
}

#[test]
fn the_clipboard_resets_auto_drop_and_copies_printable() {
    let mut session = load(SINGLE);
    let mut clipboard = Clipboard::default();
    session.set_auto_drop(&[0], false).unwrap();
    session.set_printable(&[0], false).unwrap();
    session.copy_objects(&[(0, 0)], &mut clipboard).unwrap();
    session.paste_objects(&clipboard).unwrap();
    let pasted = &session.project().objects()[1];
    // Fresh ModelObject defaults (`Selection.cpp:2127-2144`): auto_drop true; instance
    // printable copied by add_instance(*src).
    assert!(pasted.instances()[0].auto_drop());
    assert!(!pasted.instances()[0].printable());
    assert!(!session.project().objects()[0].instances()[0].auto_drop());
}

#[test]
fn cut_copies_and_removes_the_selected_objects() {
    let mut session = load(TWO_OBJECTS);
    let mut clipboard = Clipboard::default();
    session.cut_objects(&[(0, 0)], &mut clipboard).unwrap();
    assert_eq!(session.project().objects().len(), 1);
    assert_eq!(session.project().objects()[0].id(), 4);
    assert_eq!(session.plates()[0].instances, vec![(0, 0)]);
    session.paste_objects(&clipboard).unwrap();
    assert_eq!(session.project().objects().len(), 2);
    // The remaining object at (200, 80) does not hold the start cell (80, 50).
    assert_eq!(offset(&session, 1, 0), [80.0, 50.0, 6.0]);

    let mut all = load(TWO_OBJECTS);
    let mut clipboard = Clipboard::default();
    all.cut_objects(&[(0, 0), (1, 0)], &mut clipboard).unwrap();
    assert!(all.project().objects().is_empty());
    assert!(all.plates()[0].instances.is_empty());
    all.paste_objects(&clipboard).unwrap();
    assert_eq!(all.project().objects().len(), 2);
    // Expected displacements from the clone-selection probe's `paste_after_cut` mode.
    assert_eq!(offset(&all, 0, 0), [80.0, 109.0, 6.0]);
    assert_eq!(offset(&all, 1, 0), [200.0, 139.0, 6.0]);
}

#[test]
fn pasted_multi_instance_objects_stack_on_the_current_plate() {
    let mut session = load(TWO_INSTANCE);
    let mut clipboard = Clipboard::default();
    session
        .copy_objects(&[(0, 0), (0, 1)], &mut clipboard)
        .unwrap();
    session.paste_objects(&clipboard).unwrap();
    assert_eq!(session.project().objects().len(), 2);
    let pasted = &session.project().objects()[1];
    assert_eq!(pasted.instances().len(), 2);
    // Both instances take the one displacement (80, 50, 6): the first instance's bbox centre
    // with the empty-cell start cell kept by the second instance.
    assert_eq!(offset(&session, 1, 0), [80.0, 50.0, 6.0]);
    assert_eq!(offset(&session, 1, 1), [80.0, 50.0, 6.0]);
    // The fixture's plate lists only the original instance 0; the paste registers both
    // instances of the pasted object.
    assert_eq!(session.plates()[0].instances, vec![(0, 0), (1, 0), (1, 1)]);
}

#[test]
fn the_grid_keeps_the_build_volume_epsilon_column() {
    let mut session = load(NINETEEN);
    let mut clipboard = Clipboard::default();
    session.copy_objects(&[(0, 0)], &mut clipboard).unwrap();
    session.paste_objects(&clipboard).unwrap();
    assert_eq!(session.project().objects().len(), 2);
    // Expected displacement from the clone-selection probe's clone1 mode on this fixture;
    // without the epsilon the grid lacks the x = 210 column and picks (110, 130).
    assert_eq!(offset(&session, 1, 0), [90.0, 110.0, 5.0]);
}

#[test]
fn empty_cell_hull_uses_the_first_instance_rotated_by_z_only() {
    let mut session = load(TWO_INSTANCE_SCALED);
    let mut clipboard = Clipboard::default();
    session
        .copy_objects(&[(0, 0), (0, 1)], &mut clipboard)
        .unwrap();
    session.paste_objects(&clipboard).unwrap();
    assert_eq!(session.project().objects().len(), 2);
    // Expected displacement from the clone-selection probe's clone1 mode on this fixture.
    // Upstream uses the first instance's 50 x 14 hull for both instances, so (80, 35) stays
    // free; the second instance's own 3x-Y hull would cover it and push the paste to (80, 20).
    assert_eq!(offset(&session, 1, 0), [80.0, 35.0, 6.0]);
    assert_eq!(offset(&session, 1, 1), [80.0, 35.0, 6.0]);
}

#[test]
fn a_paste_on_plate_two_lands_at_its_centre_on_that_plate() {
    let mut session = load(TWO_PLATES);
    let mut clipboard = Clipboard::default();
    session.copy_objects(&[(0, 0)], &mut clipboard).unwrap();
    session.select_plate(1).unwrap();
    session.paste_objects(&clipboard).unwrap();
    assert_eq!(session.project().objects().len(), 3);
    // Plate 2 origin (264, 0) + centre (110, 110); the cube's z is grounded from the build
    // volume centre 125 to the bed (cube mesh -5..5 -> instance z 5).
    assert_eq!(offset(&session, 2, 0), [374.0, 110.0, 5.0]);
    let plates = session.plates();
    assert_eq!(plates[0].instances, vec![(0, 0)]);
    assert_eq!(plates[1].instances, vec![(1, 0), (2, 0)]);
}

#[test]
fn copy_paste_clone_and_cut_refuse_invalid_input() {
    let mut session = load(SINGLE);
    let mut clipboard = Clipboard::default();
    assert!(matches!(
        session.copy_objects(&[], &mut clipboard),
        Err(SliceError::InvalidInput(_))
    ));
    assert!(matches!(
        session.copy_objects(&[(9, 0)], &mut clipboard),
        Err(SliceError::InvalidInput(_))
    ));
    assert!(matches!(
        session.copy_objects(&[(0, 9)], &mut clipboard),
        Err(SliceError::InvalidInput(_))
    ));
    assert!(matches!(
        session.delete_selection(&[(0, 9, 0)]),
        Err(SliceError::InvalidInput(_))
    ));
    assert!(matches!(
        session.paste_objects(&clipboard),
        Err(SliceError::InvalidInput(_))
    ));
    assert!(matches!(
        session.clone_objects(&[(0, 0)], 0, None, &mut clipboard),
        Err(SliceError::InvalidInput(_))
    ));
    assert!(matches!(
        session.clone_objects(&[(0, 0)], 1001, None, &mut clipboard),
        Err(SliceError::InvalidInput(_))
    ));
    // A refused copy leaves the previous clipboard in place.
    session.copy_objects(&[(0, 0)], &mut clipboard).unwrap();
    assert!(session.copy_objects(&[(9, 0)], &mut clipboard).is_err());
    session.paste_objects(&clipboard).unwrap();
    assert_eq!(session.project().objects().len(), 2);
}

#[path = "plater_copy_paste_tests/live_slice.rs"]
mod live_slice;
#[path = "plater_copy_paste_tests/paste_order.rs"]
mod paste_order;
