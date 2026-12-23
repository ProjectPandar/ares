//! World/Object coordinates for one whole copy (`docs/architecture/2026-12-23-plater-object-coordinates.md`):
//! the Position, Scale and Size field values and edits through `Selection.cpp:1279-1341, 1627-1706`
//! and `GizmoObjectManipulation.cpp:115-205, 317-349, 408-498`.

use std::f64::consts::{FRAC_1_SQRT_2, FRAC_PI_4, FRAC_PI_6};

use ares_core::{CoordinateType, PlaterSession, PositionEdit, ScaleEdit};

use super::{SINGLE, about_x, about_z, assert_plate_like_native, load};

const SIBLINGS: &str = "tests/parity/plater-scale/two-instances.3mf";

type M3 = [[f64; 3]; 3];

fn mul(a: &M3, b: &M3) -> M3 {
    std::array::from_fn(|row| {
        std::array::from_fn(|column| (0..3).map(|k| a[row][k] * b[k][column]).sum())
    })
}

fn diag(values: [f64; 3]) -> M3 {
    std::array::from_fn(|row| {
        std::array::from_fn(|column| if row == column { values[row] } else { 0.0 })
    })
}

fn linear_at(linear: &M3, offset: [f64; 3]) -> [f64; 16] {
    let mut matrix = [0.0; 16];
    for column in 0..3 {
        for row in 0..3 {
            matrix[column * 4 + row] = linear[row][column];
        }
    }
    matrix[12..15].copy_from_slice(&offset);
    matrix[15] = 1.0;
    matrix
}

fn assert_at(session: &PlaterSession, (object, instance): (usize, usize), expected: [f64; 16]) {
    let actual = session
        .instance_transform(object, instance)
        .unwrap()
        .to_column_major();
    for (index, (actual, expected)) in actual.iter().zip(expected).enumerate() {
        assert!(
            (actual - expected).abs() < 1e-9,
            "object {object} instance {instance} [{index}]: {actual:?} != {expected:?}"
        );
    }
}

fn assert_fields(
    session: &PlaterSession,
    coordinates: CoordinateType,
    scale: [f64; 3],
    size: [f64; 3],
) {
    let (actual_scale, actual_size) = session.scale_and_size(0, 0, coordinates).unwrap();
    for axis in 0..3 {
        assert!(
            (actual_scale[axis] - scale[axis]).abs() < 1e-6,
            "scale {axis}: {actual_scale:?} != {scale:?}"
        );
        assert!(
            (actual_size[axis] - size[axis]).abs() < 1e-6,
            "size {axis}: {actual_size:?} != {size:?}"
        );
    }
}

#[test]
fn plater_object_move_of_a_turned_cube_follows_its_axis_like_native() {
    let mut session = load(SINGLE);
    session
        .rotate_instance(0, 0, [0.0, 0.0, FRAC_PI_4])
        .unwrap();
    assert_eq!(
        session
            .instance_position(0, 0, CoordinateType::World)
            .unwrap(),
        [110.0, 110.0, 5.0]
    );
    assert_eq!(
        session
            .instance_position(0, 0, CoordinateType::Object)
            .unwrap(),
        [0.0, 0.0, 0.0]
    );

    // N1: Rz45 * (10, 0, 0) is (7.0710678, 7.0710678, 0), added to the offset.
    session
        .set_instance_position(
            0,
            0,
            PositionEdit {
                axis: 0,
                value: 10.0,
            },
            CoordinateType::Object,
        )
        .unwrap();
    let offset = [
        110.0 + 10.0 * FRAC_1_SQRT_2,
        110.0 + 10.0 * FRAC_1_SQRT_2,
        5.0,
    ];
    assert_at(&session, (0, 0), linear_at(&about_z(45.0), offset));
    assert_eq!(
        session
            .instance_position(0, 0, CoordinateType::Object)
            .unwrap(),
        [0.0, 0.0, 0.0]
    );
    assert_plate_like_native("object-move-turned", &session, 1);
}

#[test]
fn plater_object_move_of_a_tilted_cube_drops_after_the_move() {
    let mut session = load(SINGLE);
    session
        .rotate_instance(0, 0, [FRAC_PI_6, 0.0, 0.0])
        .unwrap();
    let grounded = 5.0 * (FRAC_PI_6.cos() + FRAC_PI_6.sin());
    assert!(
        (session.instance_transform(0, 0).unwrap().to_column_major()[14] - grounded).abs() < 1e-9
    );

    // N2: Rx30 * (0, 0, 10) is (0, -5, 8.6602540); the raised cube then drops back by 10.
    session
        .set_instance_position(
            0,
            0,
            PositionEdit {
                axis: 2,
                value: 10.0,
            },
            CoordinateType::Object,
        )
        .unwrap();
    let offset = [110.0, 105.0, grounded];
    assert_at(&session, (0, 0), linear_at(&about_x(30.0), offset));
    assert_eq!(
        session
            .instance_position(0, 0, CoordinateType::Object)
            .unwrap(),
        [0.0, 0.0, 0.0]
    );
}

#[test]
fn plater_object_size_of_a_turned_cube_scales_its_own_axis_like_native() {
    let mut session = load(SINGLE);
    session
        .rotate_instance(0, 0, [0.0, 0.0, FRAC_PI_4])
        .unwrap();
    assert_fields(
        &session,
        CoordinateType::World,
        [100.0; 3],
        [14.1421356, 14.1421356, 10.0],
    );
    assert_fields(&session, CoordinateType::Object, [100.0; 3], [10.0; 3]);

    // N3: Object Size X 12 mm (uniform off) is Rz45 * diag(1.2, 1, 1) about the cube centre.
    session
        .set_size(
            0,
            0,
            ScaleEdit {
                axis: 0,
                value: 12.0,
                uniform: false,
            },
            CoordinateType::Object,
        )
        .unwrap();
    assert_at(
        &session,
        (0, 0),
        linear_at(
            &mul(&about_z(45.0), &diag([1.2, 1.0, 1.0])),
            [110.0, 110.0, 5.0],
        ),
    );
    assert_fields(
        &session,
        CoordinateType::Object,
        [120.0, 100.0, 100.0],
        [12.0, 10.0, 10.0],
    );
    assert_plate_like_native("object-size-turned", &session, 1);

    // A scaled and turned object: Object Size Y 12 mm on 12 x 10 x 10 gives diag(1.2, 1.2, 1).
    session
        .set_size(
            0,
            0,
            ScaleEdit {
                axis: 1,
                value: 12.0,
                uniform: false,
            },
            CoordinateType::Object,
        )
        .unwrap();
    assert_at(
        &session,
        (0, 0),
        linear_at(
            &mul(&about_z(45.0), &diag([1.2, 1.2, 1.0])),
            [110.0, 110.0, 5.0],
        ),
    );
    assert_fields(
        &session,
        CoordinateType::Object,
        [120.0, 120.0, 100.0],
        [12.0, 12.0, 10.0],
    );
    assert_plate_like_native("object-size-scaled-turned", &session, 1);
}

#[test]
fn plater_object_move_and_size_of_a_mirrored_turned_cube_follow_its_rotation() {
    let mut session = load(SINGLE);
    session.mirror(0, 0, 0).unwrap();
    session
        .rotate_instance(0, 0, [0.0, 0.0, FRAC_PI_4])
        .unwrap();
    let mirror = mul(&about_z(45.0), &diag([-1.0, 1.0, 1.0]));
    assert_at(&session, (0, 0), linear_at(&mirror, [110.0, 110.0, 5.0]));

    // extract_rotation_scale gives the proper rotation Rz45; the move is Rz45 * (10, 0, 0).
    session
        .set_instance_position(
            0,
            0,
            PositionEdit {
                axis: 0,
                value: 10.0,
            },
            CoordinateType::Object,
        )
        .unwrap();
    let moved = [
        110.0 + 10.0 * FRAC_1_SQRT_2,
        110.0 + 10.0 * FRAC_1_SQRT_2,
        5.0,
    ];
    assert_at(&session, (0, 0), linear_at(&mirror, moved));

    // Object Size X 12 mm keeps the mirror and scales the object's X column: Rz45 * diag(-1.2, 1, 1).
    assert_fields(&session, CoordinateType::Object, [100.0; 3], [10.0; 3]);
    session
        .set_size(
            0,
            0,
            ScaleEdit {
                axis: 0,
                value: 12.0,
                uniform: false,
            },
            CoordinateType::Object,
        )
        .unwrap();
    assert_at(
        &session,
        (0, 0),
        linear_at(&mul(&mirror, &diag([1.2, 1.0, 1.0])), moved),
    );
    assert_fields(
        &session,
        CoordinateType::Object,
        [120.0, 100.0, 100.0],
        [12.0, 10.0, 10.0],
    );
    assert_plate_like_native("object-mirrored-move-size", &session, 1);
}

#[test]
fn plater_object_move_of_copies_with_different_z_turns_syncs_height_like_native() {
    let mut session = load(SIBLINGS);
    session
        .rotate_instance(0, 0, [0.0, 0.0, FRAC_PI_4])
        .unwrap();
    session
        .rotate_instance(0, 1, [0.0, 0.0, std::f64::consts::FRAC_PI_2])
        .unwrap();
    assert_at(
        &session,
        (0, 0),
        linear_at(&about_z(45.0), [90.0, 110.0, 5.0]),
    );
    assert_at(
        &session,
        (0, 1),
        linear_at(&about_z(90.0), [130.0, 110.0, 5.0]),
    );

    session
        .set_instance_position(
            0,
            0,
            PositionEdit {
                axis: 0,
                value: 10.0,
            },
            CoordinateType::Object,
        )
        .unwrap();
    session
        .set_instance_position(
            0,
            0,
            PositionEdit {
                axis: 2,
                value: -2.0,
            },
            CoordinateType::Object,
        )
        .unwrap();
    let a = [
        90.0 + 10.0 * FRAC_1_SQRT_2,
        110.0 + 10.0 * FRAC_1_SQRT_2,
        3.0,
    ];
    assert_at(&session, (0, 0), linear_at(&about_z(45.0), a));
    assert_at(
        &session,
        (0, 1),
        linear_at(&about_z(90.0), [130.0, 110.0, 3.0]),
    );
    assert_plate_like_native("object-move-turned-copies", &session, 1);
}

#[test]
fn plater_position_field_equal_to_the_shown_value_changes_nothing() {
    let mut session = load(SINGLE);
    session.translate_instance(0, 0, [0.004, 0.0, 0.0]).unwrap();
    let before = session.instance_transform(0, 0).unwrap();
    // The field shows 110.00; the edit of 110 is within EPSILON of the rounded value.
    session
        .set_instance_position(
            0,
            0,
            PositionEdit {
                axis: 0,
                value: 110.0,
            },
            CoordinateType::World,
        )
        .unwrap();
    assert_eq!(before, session.instance_transform(0, 0).unwrap());
}
