//! Align and distribute in Object coordinates (`docs/architecture/2026-12-25-plater-object-align.md`):
//! `GLGizmoAlignment.cpp:24-49, 276-531, 581-619, 709-764`.

use std::f64::consts::FRAC_PI_6;

use ares_core::plater::{AlignParent, AlignType, DistributeType, PartsAlign, PartsSelectionMode};
use ares_core::{ConfigOverrides, CoordinateType, PlaterSession};

use super::super::align_parts::{offset as volume_offset, parts_session};
use super::{
    about_x, about_z, assert_oracle_like_native, assert_plate_like_native, load,
    rotation_about_offset,
};

const SIBLINGS: &str = "tests/parity/plater-scale/two-instances.3mf";

fn assert_volume_offsets(session: &PlaterSession, expected: [[f64; 3]; 3]) {
    for (volume, want) in expected.into_iter().enumerate() {
        let got = volume_offset(session, volume);
        assert!(
            got.iter().zip(want).all(|(a, b)| (a - b).abs() < 1e-9),
            "volume {volume}: {got:?} != {want:?}"
        );
    }
}

fn assert_at(
    session: &PlaterSession,
    key: (usize, usize),
    rotations: &[[[f64; 3]; 3]],
    offset: [f64; 3],
) {
    let actual = session
        .instance_transform(key.0, key.1)
        .unwrap()
        .to_column_major();
    let expected = rotation_about_offset(rotations, offset);
    for (index, (a, b)) in actual.iter().zip(expected).enumerate() {
        assert!(
            (a - b).abs() < 1e-9,
            "object {} instance {} [{index}]: {a:?} != {b:?}",
            key.0,
            key.1
        );
    }
}

fn assert_offsets(session: &PlaterSession, expected: [[f64; 3]; 2]) {
    for (instance, want) in expected.into_iter().enumerate() {
        let actual = session
            .instance_transform(0, instance)
            .unwrap()
            .to_column_major();
        let got = [actual[12], actual[13], actual[14]];
        assert!(
            got.iter().zip(want).all(|(a, b)| (a - b).abs() < 1e-9),
            "instance {instance}: {got:?} != {want:?}"
        );
    }
}

#[test]
fn plater_object_align_parts_center_x_like_native() {
    let mut session = parts_session();
    session
        .rotate_instance(0, 0, [0.0, 0.0, FRAC_PI_6])
        .unwrap();
    session
        .align_parts(
            (0, 0),
            &[0, 1],
            PartsSelectionMode::Volume,
            PartsAlign {
                align_type: AlignType::XCenter,
                parent: AlignParent::Selection,
                coordinates: CoordinateType::Object,
            },
        )
        .unwrap();
    assert_volume_offsets(
        &session,
        [[-17.5, -20.0, -4.0], [-17.5, 0.0, 4.0], [25.0, 20.0, 0.0]],
    );
    let oracle = session.save_project(&ConfigOverrides::default()).unwrap();
    assert_oracle_like_native("align-parts-object-center-x", &mut session, oracle, 1);
}

#[test]
fn plater_object_align_parts_parent_z_like_native() {
    let mut session = parts_session();
    session
        .rotate_instance(0, 0, [0.0, 0.0, FRAC_PI_6])
        .unwrap();
    session
        .align_parts(
            (0, 0),
            &[1, 2],
            PartsSelectionMode::Volume,
            PartsAlign {
                align_type: AlignType::ZMin,
                parent: AlignParent::Plate,
                coordinates: CoordinateType::Object,
            },
        )
        .unwrap();
    assert_volume_offsets(
        &session,
        [[-25.0, -20.0, -4.0], [-10.0, 0.0, 0.0], [25.0, 20.0, -4.0]],
    );
    let oracle = session.save_project(&ConfigOverrides::default()).unwrap();
    assert_oracle_like_native("align-parts-object-parent-zmin", &mut session, oracle, 1);
}

#[test]
fn plater_object_align_copies_xmin_like_native() {
    let mut session = load(SIBLINGS);
    session
        .rotate_instance(0, 0, [0.0, 0.0, FRAC_PI_6])
        .unwrap();
    session
        .rotate_instance(0, 1, [0.0, 0.0, FRAC_PI_6])
        .unwrap();
    let turned = about_z(30.0);
    assert_at(&session, (0, 0), &[turned], [90.0, 110.0, 5.0]);
    assert_at(&session, (0, 1), &[turned], [130.0, 110.0, 5.0]);
    session
        .align_instances(
            &[(0, 0), (0, 1)],
            AlignType::XMin,
            AlignParent::Selection,
            CoordinateType::Object,
        )
        .unwrap();
    assert_at(&session, (0, 0), &[turned], [90.0, 110.0, 5.0]);
    assert_at(&session, (0, 1), &[turned], [100.0, 92.67949192431124, 5.0]);
    assert_plate_like_native("align-copies-object-xmin", &mut session, 1);
}

#[test]
fn plater_object_align_distribute_copies_like_native() {
    let mut session = load(SIBLINGS);
    session.set_number_of_copies(0, 3).unwrap();
    let wanted = [[90.0, 110.0, 5.0], [100.0, 110.0, 5.0], [130.0, 110.0, 5.0]];
    for (instance, want) in wanted.into_iter().enumerate() {
        let matrix = session
            .instance_transform(0, instance)
            .unwrap()
            .to_column_major();
        let shift = [want[0] - matrix[12], want[1] - matrix[13], 0.0];
        session.translate_instance(0, instance, shift).unwrap();
    }
    session
        .rotate_instance(0, 0, [0.0, 0.0, FRAC_PI_6])
        .unwrap();
    session
        .rotate_instance(0, 1, [0.0, 0.0, FRAC_PI_6])
        .unwrap();
    session
        .rotate_instance(0, 2, [0.0, 0.0, FRAC_PI_6])
        .unwrap();
    let turned = about_z(30.0);
    session
        .distribute_instances(
            &[(0, 0), (0, 1), (0, 2)],
            DistributeType::X,
            CoordinateType::Object,
        )
        .unwrap();
    assert_at(&session, (0, 0), &[turned], [90.0, 110.0, 5.0]);
    assert_at(&session, (0, 1), &[turned], [107.5, 114.330127018922, 5.0]);
    assert_at(&session, (0, 2), &[turned], [130.0, 110.0, 5.0]);
    assert_plate_like_native("distribute-copies-object-x", &mut session, 1);
}

#[test]
fn plater_object_align_tilted_drop_like_native() {
    let mut session = load(SIBLINGS);
    session
        .rotate_instance(0, 0, [FRAC_PI_6, 0.0, 0.0])
        .unwrap();
    session.translate_instance(0, 1, [0.0, 20.0, 0.0]).unwrap();
    let z = 5.0 * (FRAC_PI_6.cos() + FRAC_PI_6.sin());
    let tilted = about_x(30.0);
    assert_at(&session, (0, 0), &[tilted], [90.0, 110.0, z]);
    assert_at(&session, (0, 1), &[tilted], [130.0, 130.0, z]);
    session
        .align_instances(
            &[(0, 0), (0, 1)],
            AlignType::YMax,
            AlignParent::Selection,
            CoordinateType::Object,
        )
        .unwrap();
    assert_at(&session, (0, 0), &[tilted], [90.0, 125.0, z]);
    assert_at(&session, (0, 1), &[tilted], [130.0, 130.0, z]);
    assert_plate_like_native("align-tilted-object-ymax-drop", &mut session, 1);
}

#[test]
fn plater_object_align_world_like_native() {
    let mut session = load(SIBLINGS);
    session
        .align(&[0], AlignType::XCenter, AlignParent::Selection)
        .unwrap();
    assert_offsets(&session, [[110.0, 110.0, 5.0], [110.0, 110.0, 5.0]]);
    let mut turned = load(SIBLINGS);
    turned.rotate_instance(0, 0, [0.0, 0.0, FRAC_PI_6]).unwrap();
    turned.rotate_instance(0, 1, [0.0, 0.0, FRAC_PI_6]).unwrap();
    turned
        .align_instances(
            &[(0, 0), (0, 1)],
            AlignType::XMin,
            AlignParent::Selection,
            CoordinateType::World,
        )
        .unwrap();
    // World axes: frame X is world X; centers are 90 and 130, so the second moves -40.
    assert_at(&turned, (0, 1), &[about_z(30.0)], [90.0, 110.0, 5.0]);
}

#[test]
fn plater_object_align_follows_upstream_gates() {
    let mut session = load(SIBLINGS);
    assert!(
        session
            .align_instances(
                &[(0, 0)],
                AlignType::XMin,
                AlignParent::Selection,
                CoordinateType::Object
            )
            .is_err()
    );
    assert!(
        session
            .distribute_instances(&[(0, 0), (0, 1)], DistributeType::X, CoordinateType::Object)
            .is_err()
    );
    // Auto-Drop on refuses whole-instance Z align and distribute; parts sessions may do it.
    session
        .align_instances(
            &[(0, 0), (0, 1)],
            AlignType::ZMin,
            AlignParent::Selection,
            CoordinateType::Object,
        )
        .unwrap_err();
    let mut parts = parts_session();
    parts
        .align_parts(
            (0, 0),
            &[0, 1],
            PartsSelectionMode::Volume,
            PartsAlign {
                align_type: AlignType::ZMin,
                parent: AlignParent::Plate,
                coordinates: CoordinateType::Object,
            },
        )
        .unwrap();
}

#[test]
fn plater_object_align_selected_copies_only() {
    let mut session = load(SIBLINGS);
    session.set_number_of_copies(0, 3).unwrap();
    let before = session.instance_transform(0, 1).unwrap().to_column_major();
    session
        .align_instances(
            &[(0, 0), (0, 2)],
            AlignType::XMin,
            AlignParent::Selection,
            CoordinateType::Object,
        )
        .unwrap();
    let after = session.instance_transform(0, 1).unwrap().to_column_major();
    for (a, b) in after.iter().zip(before) {
        assert!((a - b).abs() < 1e-9, "unselected copy 1 moved");
    }
    let x = |instance| {
        let m = session
            .instance_transform(0, instance)
            .unwrap()
            .to_column_major();
        m[12]
    };
    assert!((x(0) - x(2)).abs() < 1e-9, "selected copies not aligned");
}

#[test]
fn plater_object_align_web_bindings_match_core() {
    use ares_core::ConfigOverrides;
    use ares_wasm::PlaterSession as WasmSession;

    use crate::runner::repo_root;

    fn expect<T, E>(result: Result<T, E>) -> T {
        match result {
            Ok(value) => value,
            Err(_) => panic!("wasm binding returned an error"),
        }
    }

    let input = std::fs::read(repo_root().join(SIBLINGS)).unwrap();
    let mut core = load(SIBLINGS);
    let mut wasm = WasmSession::from_bytes(input.clone(), "two.3mf".to_owned()).unwrap();
    core.rotate_instance(0, 0, [0.0, 0.0, FRAC_PI_6]).unwrap();
    expect(wasm.rotate(0, 0, vec![0.0, 0.0, FRAC_PI_6]));
    core.align_instances(
        &[(0, 0), (0, 1)],
        AlignType::XMin,
        AlignParent::Selection,
        CoordinateType::Object,
    )
    .unwrap();
    expect(wasm.align_instances("[[0,0],[0,1]]", 2, 0, "object"));
    assert_eq!(
        core.save_project(&ConfigOverrides::default()).unwrap(),
        expect(wasm.save_project(None, None, None))
    );

    let parts = super::super::align_parts::parts_input();
    let mut core = PlaterSession::load(parts.clone()).unwrap();
    let mut wasm = WasmSession::from_bytes(parts, "parts.3mf".to_owned()).unwrap();
    core.split_to_parts(0, 0).unwrap();
    expect(wasm.split_to_parts(0, 0, None));
    core.rotate_instance(0, 0, [0.0, 0.0, FRAC_PI_6]).unwrap();
    expect(wasm.rotate(0, 0, vec![0.0, 0.0, FRAC_PI_6]));
    core.align_parts(
        (0, 0),
        &[0, 1],
        PartsSelectionMode::Volume,
        PartsAlign {
            align_type: AlignType::XCenter,
            parent: AlignParent::Selection,
            coordinates: CoordinateType::Object,
        },
    )
    .unwrap();
    expect(wasm.align_parts(
        0,
        0,
        r#"{"volumes":[0,1],"mode":1,"alignType":4,"parent":0,"coordinates":"object"}"#,
    ));
    assert_eq!(
        core.save_project(&ConfigOverrides::default()).unwrap(),
        expect(wasm.save_project(None, None, None))
    );
}
