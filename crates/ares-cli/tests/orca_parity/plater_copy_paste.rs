//! Copy, cut, paste and group clone on the plater session
//! (`docs/architecture/web-plate-copy-paste.md`). Expected positions come from
//! `Selection.cpp:3293-3362` and the fixture geometry; Native slices the saved project and Ares
//! slices the same saved file.

use ares_core::{Clipboard, ConfigOverrides, PlaterSession};

use super::{assert_oracle_like_native, load};

/// One 50 x 14 x 12 prism at (80, 50, 6) on a 270 x 270 bed.
const SINGLE: &str = "tests/parity/planar-cut/clone-single.3mf";
/// Two 50 x 14 x 12 prisms at (80, 50, 6) and (200, 80, 6) on one plate.
const TWO_OBJECTS: &str = "tests/parity/planar-cut/align-front-two-objects.3mf";
/// Ender-3, 220 x 220 bed, height 250: one cube at (110, 110, 5).
const ENDER3: &str = "tests/parity/orca_cli_ender3.3mf";
/// One prism with two instances: first instance centre (80, 50), second (200, 80).
const TWO_INSTANCE: &str = "tests/parity/planar-cut/clone-two-instance.3mf";
/// The second instance scaled 3x in Y at the same (80, 50) centre.
const TWO_INSTANCE_SCALED: &str = "tests/parity/planar-cut/clone-two-instance-scaled.3mf";
/// Ender-3, 220 x 220 bed: a 19 x 19 x 10 cube at (110, 110, 5).
const NINETEEN: &str = "tests/parity/planar-cut/clone-nineteen.3mf";

fn offset(session: &PlaterSession, object: usize, instance: usize) -> [f64; 3] {
    let matrix = session
        .instance_transform(object, instance)
        .unwrap()
        .to_column_major();
    [matrix[12], matrix[13], matrix[14]]
}

fn assert_saved_like_native(label: &str, session: &PlaterSession, plate: u32) {
    let saved = session.save_project(&ConfigOverrides::default()).unwrap();
    let reloaded = PlaterSession::load(saved.clone()).unwrap();
    assert_oracle_like_native(label, &reloaded, saved, plate);
}

#[test]
fn a_group_clone_slices_like_native_on_the_saved_project() {
    let mut session = load(TWO_OBJECTS);
    let mut clipboard = Clipboard::default();
    session
        .clone_objects(&[(1, 0), (0, 0)], 1, None, &mut clipboard)
        .unwrap();
    // bbox_all is x 55..225 (170) by y 43..87 (44), so shift_all = (0, 44); the nearest
    // empty cell for the first object is its start cell (80, 50); instance_shift for object 1
    // is (120, 30).
    assert_eq!(offset(&session, 2, 0), [80.0, 94.0, 6.0]);
    assert_eq!(offset(&session, 3, 0), [200.0, 124.0, 6.0]);
    assert_saved_like_native("copy-paste-group-clone", &session, 1);
}

#[test]
fn copying_and_pasting_one_object_slices_like_native() {
    let mut session = load(SINGLE);
    let mut clipboard = Clipboard::default();
    session.copy_objects(&[(0, 0)], &mut clipboard).unwrap();
    session.paste_objects(&clipboard).unwrap();
    // Single arm: step 51 x 15 from (80, 50); the source cell is held, so (80, 35) is first.
    assert_eq!(offset(&session, 1, 0), [80.0, 35.0, 6.0]);
    assert_saved_like_native("copy-paste-single", &session, 1);
}

#[test]
fn cutting_and_pasting_a_selected_object_slices_like_native() {
    let mut session = load(TWO_OBJECTS);
    let mut clipboard = Clipboard::default();
    session.cut_objects(&[(0, 0)], &mut clipboard).unwrap();
    assert_eq!(session.project().objects().len(), 1);
    session.paste_objects(&clipboard).unwrap();
    // The remaining object does not hold the start cell (80, 50).
    assert_eq!(offset(&session, 1, 0), [80.0, 50.0, 6.0]);
    assert_saved_like_native("copy-paste-cut", &session, 1);
}

#[test]
fn cutting_one_instance_then_pasting_slices_like_native() {
    let mut session = load(TWO_INSTANCE);
    let mut clipboard = Clipboard::default();
    session.cut_objects(&[(0, 1)], &mut clipboard).unwrap();
    assert_eq!(session.project().objects().len(), 1);
    assert_eq!(session.project().objects()[0].instances().len(), 1);
    session.paste_objects(&clipboard).unwrap();
    assert_eq!(session.project().objects()[1].instances().len(), 1);
    assert_eq!(offset(&session, 1, 0), [200.0, 80.0, 6.0]);
    assert_saved_like_native("copy-paste-cut-instance", &session, 1);
}

#[test]
fn the_build_volume_epsilon_position_slices_like_native() {
    let mut session = load(NINETEEN);
    let mut clipboard = Clipboard::default();
    session.copy_objects(&[(0, 0)], &mut clipboard).unwrap();
    session.paste_objects(&clipboard).unwrap();
    // Probe clone1: the epsilon adds the 19 mm grid's x = 210 column, changing the tie order
    // from (110, 130) without it to (90, 110).
    assert_eq!(offset(&session, 1, 0), [90.0, 110.0, 5.0]);
    assert_saved_like_native("copy-paste-epsilon", &session, 1);
}

#[test]
fn the_first_instance_hull_position_slices_like_native() {
    let mut session = load(TWO_INSTANCE_SCALED);
    let mut clipboard = Clipboard::default();
    session
        .copy_objects(&[(0, 0), (0, 1)], &mut clipboard)
        .unwrap();
    session.paste_objects(&clipboard).unwrap();
    // Probe clone1: the first instance's 50 x 14 hull leaves (80, 35) free for both instances.
    assert_eq!(offset(&session, 1, 0), [80.0, 35.0, 6.0]);
    assert_eq!(offset(&session, 1, 1), [80.0, 35.0, 6.0]);
    assert_saved_like_native("copy-paste-first-hull", &session, 1);
}

#[test]
fn pasting_on_the_second_plate_slices_that_plate_like_native() {
    let mut session = load(ENDER3);
    session.add_plate().unwrap();
    let mut clipboard = Clipboard::default();
    session.copy_objects(&[(0, 0)], &mut clipboard).unwrap();
    session.select_plate(1).unwrap();
    session.paste_objects(&clipboard).unwrap();
    // Plate 2 origin 264 plus centre 110; z grounded from the build-volume centre 125 to 5.
    assert_eq!(offset(&session, 1, 0), [374.0, 110.0, 5.0]);
    assert_eq!(session.plates()[0].instances, vec![(0, 0)]);
    assert_eq!(session.plates()[1].instances, vec![(1, 0)]);
    assert_saved_like_native("copy-paste-plate-two", &session, 2);
}

/// Two tetrahedron objects sharing the same input file; the second is rotated, scaled and
/// mirrored.
const PARTS_TWO: &str = "tests/parity/planar-cut/clipboard-parts-two.3mf";

#[test]
fn pasting_a_part_on_a_rotated_scaled_mirrored_instance_slices_like_native() {
    let mut session = load(PARTS_TWO);
    let mut clipboard = Clipboard::default();
    session.copy_parts(&[(0, 0, 0)], &mut clipboard).unwrap();
    session.paste_parts(1, 0, &clipboard).unwrap();
    // The hand-computed offset in core tests is (3.5,-19/3,0); world translation is
    // (205,63,2) after the destination instance.
    let matrix = session
        .instance_transform(1, 0)
        .unwrap()
        .then(session.project().objects()[1].volumes()[1].transform())
        .to_column_major();
    assert!((matrix[12] - 205.0).abs() < 1e-9);
    assert!((matrix[13] - 63.0).abs() < 1e-9);
    assert!((matrix[14] - 2.0).abs() < 1e-9);
    assert_saved_like_native("paste-parts-rotated-scaled-mirrored", &session, 1);
}
