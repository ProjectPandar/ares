//! Object-axis Move arrows and Scale grabbers (`docs/architecture/2026-12-24-plater-object-handles.md`):
//! the coordinate-aware drag entry points and the handle frame (`Selection.cpp:1126-1200,
//! 1279-1341, 1627-1706`; `Geometry.cpp:431-464, 624-628`).

use std::f64::consts::{FRAC_1_SQRT_2, FRAC_PI_4};

use ares_core::{CoordinateType, InstanceFrame, PlaterSession};
use ares_wasm::PlaterSession as WasmSession;

use super::{SINGLE, about_z, assert_plate_like_native, load};
use crate::runner::repo_root;

type M3 = [[f64; 3]; 3];

const SIBLINGS: &str = "tests/parity/plater-scale/two-instances.3mf";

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

fn linear_at(linear: M3, offset: [f64; 3]) -> [f64; 16] {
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

fn assert_frame(actual: InstanceFrame, expected: InstanceFrame) {
    for (name, actual, expected) in [
        ("center", actual.center, expected.center),
        ("pivot", actual.pivot, expected.pivot),
        ("size", actual.size, expected.size),
    ] {
        for axis in 0..3 {
            assert!(
                (actual[axis] - expected[axis]).abs() < 1e-9,
                "{name}[{axis}]: {actual:?} != {expected:?}"
            );
        }
    }
    for (name, actual, expected) in [
        ("axes", actual.axes, expected.axes),
        ("move_axes", actual.move_axes, expected.move_axes),
    ] {
        for (index, (actual, expected)) in actual.iter().zip(expected).enumerate() {
            for axis in 0..3 {
                assert!(
                    (actual[axis] - expected[axis]).abs() < 1e-9,
                    "{name}[{index}][{axis}]: {actual:?} != {expected:?}"
                );
            }
        }
    }
}

fn mirror_x_then_turn() -> PlaterSession {
    let mut session = load(SINGLE);
    session.mirror(0, 0, 0).unwrap();
    session
        .rotate_instance(0, 0, [0.0, 0.0, FRAC_PI_4])
        .unwrap();
    session
}

#[test]
fn plater_object_arrow_move_of_a_turned_cube_uses_its_axis_like_native() {
    let mut session = load(SINGLE);
    session
        .rotate_instance(0, 0, [0.0, 0.0, FRAC_PI_4])
        .unwrap();
    // Arrow X drag along Rz45 X: Object displacement (10, 0, 0), offset += Rz45 * d.
    session
        .translate_instance_in(0, 0, [10.0, 0.0, 0.0], CoordinateType::Object)
        .unwrap();
    let offset = [
        110.0 + 10.0 * FRAC_1_SQRT_2,
        110.0 + 10.0 * FRAC_1_SQRT_2,
        5.0,
    ];
    assert_at(&session, (0, 0), linear_at(about_z(45.0), offset));
    assert_plate_like_native("handle-arrow-move-turned", &mut session, 1);
}

#[test]
fn plater_object_grabber_scale_of_a_turned_cube_uses_its_axis_like_native() {
    let mut session = load(SINGLE);
    session
        .rotate_instance(0, 0, [0.0, 0.0, FRAC_PI_4])
        .unwrap();
    // Grabber 1 drag ratio 1.2: Object factor (1.2, 1, 1) right-multiplies the linear part.
    session
        .scale_instance_in(0, 0, [1.2, 1.0, 1.0], CoordinateType::Object)
        .unwrap();
    assert_at(
        &session,
        (0, 0),
        linear_at(
            mul(&about_z(45.0), &diag([1.2, 1.0, 1.0])),
            [110.0, 110.0, 5.0],
        ),
    );
    assert_plate_like_native("handle-grabber-scale-turned", &mut session, 1);
}

#[test]
fn plater_mirrored_handles_and_move_axes_match_native_decompositions() {
    let session = mirror_x_then_turn();
    let c = FRAC_1_SQRT_2;
    let mirror = mul(&about_z(45.0), &diag([-1.0, 1.0, 1.0]));
    let expected = InstanceFrame {
        center: [110.0, 110.0, 5.0],
        pivot: [110.0, 110.0, 5.0],
        size: [10.0, 10.0, 10.0],
        axes: [[-c, -c, 0.0], [-c, c, 0.0], [0.0, 0.0, 1.0]],
        move_axes: [[c, c, 0.0], [-c, c, 0.0], [0.0, 0.0, 1.0]],
    };
    assert_frame(
        session
            .instance_frame(0, 0, CoordinateType::Object)
            .unwrap(),
        expected,
    );

    let mut moved = mirror_x_then_turn();
    // Arrow X points along axes[0] (-c,-c,0); Object move uses move_axes[0] (+c,+c,0).
    moved
        .translate_instance_in(0, 0, [10.0, 0.0, 0.0], CoordinateType::Object)
        .unwrap();
    let offset = [110.0 + 10.0 * c, 110.0 + 10.0 * c, 5.0];
    assert_at(&moved, (0, 0), linear_at(mirror, offset));
    assert_plate_like_native("handle-arrow-move-mirrored", &mut moved, 1);
}

#[test]
fn plater_mirrored_grabber_scale_keeps_the_mirror_like_native() {
    let mut session = mirror_x_then_turn();
    let mirror = mul(&about_z(45.0), &diag([-1.0, 1.0, 1.0]));
    session
        .scale_instance_in(0, 0, [1.2, 1.0, 1.0], CoordinateType::Object)
        .unwrap();
    assert_at(
        &session,
        (0, 0),
        linear_at(mul(&mirror, &diag([1.2, 1.0, 1.0])), [110.0, 110.0, 5.0]),
    );
    assert_plate_like_native("handle-grabber-scale-mirrored", &mut session, 1);
}

#[test]
fn plater_object_handles_of_two_copies_sync_like_native() {
    let mut moved = load(SIBLINGS);
    moved.rotate_instance(0, 0, [0.0, 0.0, FRAC_PI_4]).unwrap();
    moved
        .translate_instance_in(0, 0, [10.0, 0.0, 0.0], CoordinateType::Object)
        .unwrap();
    let a = [
        90.0 + 10.0 * FRAC_1_SQRT_2,
        110.0 + 10.0 * FRAC_1_SQRT_2,
        5.0,
    ];
    assert_at(&moved, (0, 0), linear_at(about_z(45.0), a));
    assert_at(
        &moved,
        (0, 1),
        linear_at(diag([1.0; 3]), [130.0, 110.0, 5.0]),
    );
    assert_plate_like_native("handle-arrow-move-two-copies", &mut moved, 1);

    let mut scaled = load(SIBLINGS);
    scaled.rotate_instance(0, 0, [0.0, 0.0, FRAC_PI_4]).unwrap();
    scaled
        .scale_instance_in(0, 0, [1.2, 1.0, 1.0], CoordinateType::Object)
        .unwrap();
    assert_at(
        &scaled,
        (0, 0),
        linear_at(
            mul(&about_z(45.0), &diag([1.2, 1.0, 1.0])),
            [90.0, 110.0, 5.0],
        ),
    );
    assert_at(
        &scaled,
        (0, 1),
        linear_at(diag([1.2, 1.0, 1.0]), [130.0, 110.0, 5.0]),
    );
    assert_plate_like_native("handle-grabber-scale-two-copies", &mut scaled, 1);
}

#[test]
fn web_handle_frame_and_drag_bindings_match_core() {
    let input = std::fs::read(repo_root().join(SINGLE)).unwrap();
    let mut core = mirror_x_then_turn();
    let mut wasm = WasmSession::from_bytes(input, "cube.3mf".to_owned()).unwrap();
    expect(wasm.mirror(0, 0, 0));
    expect(wasm.rotate(0, 0, vec![0.0, 0.0, FRAC_PI_4]));

    let frame: serde_json::Value =
        serde_json::from_str(&expect(wasm.instance_frame(0, 0, "object"))).unwrap();
    let expected = core.instance_frame(0, 0, CoordinateType::Object).unwrap();
    assert!((frame["center"][0].as_f64().unwrap() - expected.center[0]).abs() < 1e-9);
    assert!((frame["axes"][0][0].as_f64().unwrap() - expected.axes[0][0]).abs() < 1e-9);
    assert!((frame["moveAxes"][0][0].as_f64().unwrap() - expected.move_axes[0][0]).abs() < 1e-9);

    expect(wasm.translate(0, 0, vec![10.0, 0.0, 0.0], "object"));
    core.translate_instance_in(0, 0, [10.0, 0.0, 0.0], CoordinateType::Object)
        .unwrap();
    let core_saved = core
        .save_project(&ares_core::ConfigOverrides::default())
        .unwrap();
    assert_eq!(core_saved, expect(wasm.save_project(None, None, None)));

    expect(wasm.scale(0, 0, vec![1.2, 1.0, 1.0], "object"));
    core.scale_instance_in(0, 0, [1.2, 1.0, 1.0], CoordinateType::Object)
        .unwrap();
    let core_saved = core
        .save_project(&ares_core::ConfigOverrides::default())
        .unwrap();
    assert_eq!(core_saved, expect(wasm.save_project(None, None, None)));
}

fn expect<T, E>(result: Result<T, E>) -> T {
    match result {
        Ok(value) => value,
        Err(_) => panic!("wasm binding returned an error"),
    }
}
