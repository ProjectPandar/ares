//! An object's copies follow a move or a tilt (`docs/architecture/2026-12-23-plater-instance-sync.md`,
//! which derives every expected value): `Selection::synchronize_unselected_instances`
//! (`Selection.cpp:3045-3099`), `ensure_not_below_bed` (`:3159-3193`) and the drops of
//! `GLCanvas3D::do_move` / `do_rotate` (`GLCanvas3D.cpp:5763-5776, 5887-5905`). Native slices the
//! project the GUI exports for the session.

use std::f64::consts::{FRAC_PI_2, FRAC_PI_6};

use ares_core::{CoordinateType, PlaterSession, ScaleEdit};

use super::{SINGLE, about_x, about_z, assert_plate_like_native, load, rotation_about_offset};

/// One 10 mm cube object with copies at (90, 110, 5) and (130, 110, 5).
const SIBLINGS: &str = "tests/parity/plater-scale/two-instances.3mf";
/// Size X 20 and Size Y 20 of the cube.
const LONG_X: [[f64; 3]; 3] = [[2.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];
const LONG_Y: [[f64; 3]; 3] = [[1.0, 0.0, 0.0], [0.0, 2.0, 0.0], [0.0, 0.0, 1.0]];
const MIRROR_X: [[f64; 3]; 3] = [[-1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];

fn about_y(degrees: f64) -> [[f64; 3]; 3] {
    let (sin, cos) = degrees.to_radians().sin_cos();
    [[cos, 0.0, sin], [0.0, 1.0, 0.0], [-sin, 0.0, cos]]
}

/// Copy `instance` has the linear parts applied in order, then `offset`.
fn assert_copy(
    session: &PlaterSession,
    instance: usize,
    linear: &[[[f64; 3]; 3]],
    offset: [f64; 3],
) {
    let actual = session
        .instance_transform(0, instance)
        .unwrap()
        .to_column_major();
    let expected = rotation_about_offset(linear, offset);
    for (value, wanted) in actual.iter().zip(expected) {
        assert!(
            (value - wanted).abs() < 1e-9,
            "copy {instance}: {actual:?} != {expected:?}"
        );
    }
}

/// The two copies as boxes 20 mm long on `axis`.
fn long_boxes(axis: usize) -> PlaterSession {
    let mut session = load(SIBLINGS);
    let edit = ScaleEdit {
        axis,
        value: 20.0,
        uniform: false,
    };
    session.set_size(0, 0, edit, CoordinateType::World).unwrap();
    session
}

/// A third copy at (110, 150, 5).
fn with_third_copy(mut session: PlaterSession) -> PlaterSession {
    session.increase_instances(0, 1).unwrap();
    // "Add instance" puts it 5 % of the 220 mm bed from the last copy, at (141, 121).
    session
        .translate_instance(0, 2, [-31.0, 29.0, 0.0])
        .unwrap();
    session
}

#[test]
fn plater_tilting_one_copy_tilts_the_other() {
    let mut session = load(SIBLINGS);
    session
        .rotate_instance(0, 0, [FRAC_PI_6, 0.0, 0.0])
        .unwrap();
    let z = 5.0 * (FRAC_PI_6.cos() + FRAC_PI_6.sin());
    assert_copy(&session, 0, &[about_x(30.0)], [90.0, 110.0, z]);
    assert_copy(&session, 1, &[about_x(30.0)], [130.0, 110.0, z]);
}

#[test]
fn plater_turned_copy_tilts_about_its_own_axis_like_native() {
    let mut session = long_boxes(0);
    // A turn about Z is the copy's own.
    session
        .rotate_instance(0, 1, [0.0, 0.0, FRAC_PI_2])
        .unwrap();
    assert_copy(&session, 0, &[LONG_X], [90.0, 110.0, 5.0]);
    assert_copy(&session, 1, &[LONG_X, about_z(90.0)], [130.0, 110.0, 5.0]);

    session
        .rotate_instance(0, 0, [0.0, FRAC_PI_2, 0.0])
        .unwrap();
    assert_copy(&session, 0, &[LONG_X, about_y(90.0)], [90.0, 110.0, 10.0]);
    assert_copy(
        &session,
        1,
        &[LONG_X, about_y(90.0), about_z(90.0)],
        [130.0, 110.0, 10.0],
    );
    assert_plate_like_native("sync-tilt-turned-copy", &mut session, 1);
}

#[test]
fn plater_tilting_a_turned_copy_tilts_the_unturned_one_like_native() {
    let mut session = long_boxes(0);
    session
        .rotate_instance(0, 0, [0.0, 0.0, FRAC_PI_2])
        .unwrap();
    assert_copy(&session, 1, &[LONG_X], [130.0, 110.0, 5.0]);

    session
        .rotate_instance(0, 0, [FRAC_PI_2, 0.0, 0.0])
        .unwrap();
    assert_copy(
        &session,
        0,
        &[LONG_X, about_z(90.0), about_x(90.0)],
        [90.0, 110.0, 10.0],
    );
    assert_copy(&session, 1, &[LONG_X, about_y(-90.0)], [130.0, 110.0, 10.0]);
    assert_plate_like_native("sync-tilt-from-turned-copy", &mut session, 1);
}

#[test]
fn plater_lowering_one_copy_lowers_the_other_like_native() {
    let mut session = load(SIBLINGS);
    session.translate_instance(0, 0, [0.0, 0.0, -2.0]).unwrap();
    assert_copy(&session, 0, &[], [90.0, 110.0, 3.0]);
    assert_copy(&session, 1, &[], [130.0, 110.0, 3.0]);
    assert_plate_like_native("sync-lower", &mut session, 1);
}

#[test]
fn plater_move_does_not_leave_an_object_below_the_bed() {
    let mut session = load(SIBLINGS);
    session.translate_instance(0, 0, [0.0, 0.0, -20.0]).unwrap();
    assert_copy(&session, 0, &[], [90.0, 110.0, -4.95]);
    assert_copy(&session, 1, &[], [130.0, 110.0, -4.95]);
}

#[test]
fn plater_moving_two_of_three_copies_keeps_the_third_at_their_height_like_native() {
    let mut session = with_third_copy(load(SIBLINGS));
    session
        .translate_instances(&[(0, 0), (0, 1)], [5.0, 0.0, -2.0])
        .unwrap();
    assert_copy(&session, 0, &[], [95.0, 110.0, 3.0]);
    assert_copy(&session, 1, &[], [135.0, 110.0, 3.0]);
    assert_copy(&session, 2, &[], [110.0, 150.0, 3.0]);
    assert_plate_like_native("sync-lower-two-of-three", &mut session, 1);
}

#[test]
fn plater_turning_two_of_three_copies_leaves_the_third_like_native() {
    let mut session = with_third_copy(load(SIBLINGS));
    session
        .rotate_instances(&[(0, 0), (0, 1)], [0.0, 0.0, FRAC_PI_2])
        .unwrap();
    assert_copy(&session, 0, &[about_z(90.0)], [110.0, 90.0, 5.0]);
    assert_copy(&session, 1, &[about_z(90.0)], [110.0, 130.0, 5.0]);
    assert_copy(&session, 2, &[], [110.0, 150.0, 5.0]);
    assert_plate_like_native("sync-turn-two-of-three", &mut session, 1);
}

#[test]
fn plater_tilting_two_of_three_copies_tilts_the_third_like_native() {
    let mut session = with_third_copy(long_boxes(1));
    session
        .rotate_instance(0, 2, [0.0, 0.0, FRAC_PI_2])
        .unwrap();
    session
        .rotate_instances(&[(0, 0), (0, 1)], [FRAC_PI_2, 0.0, 0.0])
        .unwrap();
    assert_copy(&session, 0, &[LONG_Y, about_x(90.0)], [90.0, 110.0, 10.0]);
    assert_copy(&session, 1, &[LONG_Y, about_x(90.0)], [130.0, 110.0, 10.0]);
    assert_copy(
        &session,
        2,
        &[LONG_Y, about_x(90.0), about_z(90.0)],
        [110.0, 150.0, 10.0],
    );
    assert_plate_like_native("sync-tilt-two-of-three", &mut session, 1);
}

#[test]
fn plater_mirroring_one_copy_mirrors_a_turned_one_like_native() {
    let mut session = long_boxes(0);
    session
        .rotate_instance(0, 1, [0.0, 0.0, FRAC_PI_2])
        .unwrap();
    session.mirror(0, 0, 0).unwrap();
    assert_copy(&session, 0, &[LONG_X, MIRROR_X], [90.0, 110.0, 5.0]);
    assert_copy(
        &session,
        1,
        &[LONG_X, MIRROR_X, about_z(90.0)],
        [130.0, 110.0, 5.0],
    );
    assert_plate_like_native("sync-mirror-turned-copy", &mut session, 1);
}

#[test]
fn plater_laying_one_copy_on_a_face_lays_the_other_like_native() {
    let mut session = long_boxes(0);
    session
        .rotate_instance(0, 1, [0.0, 0.0, FRAC_PI_2])
        .unwrap();
    session.lay_on_face(0, 0, [1.0, 0.0, 0.0]).unwrap();
    assert_copy(&session, 0, &[LONG_X, about_y(90.0)], [90.0, 110.0, 10.0]);
    assert_copy(
        &session,
        1,
        &[LONG_X, about_y(90.0), about_z(90.0)],
        [130.0, 110.0, 10.0],
    );
    assert_plate_like_native("sync-lay-on-face", &mut session, 1);
}

#[test]
fn plater_laying_on_a_face_keeps_the_height_without_auto_drop() {
    let mut session = load(SINGLE);
    session.set_auto_drop(&[0], false).unwrap();
    session.translate_instance(0, 0, [0.0, 0.0, 7.0]).unwrap();
    session.lay_on_face(0, 0, [1.0, 0.0, 0.0]).unwrap();
    assert_copy(&session, 0, &[about_y(90.0)], [110.0, 110.0, 12.0]);
}
