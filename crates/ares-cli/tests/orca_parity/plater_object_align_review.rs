//! Review cases for Object-axis align/distribute (`docs/architecture/2026-12-25-plater-object-align.md`):
//! lowest-index frame, empty selections, scaled/mirrored frame, and Instance-mode parts.

use std::f64::consts::FRAC_PI_6;

use ares_core::plater::{
    AlignParent, AlignType, DistributeType, PartsAlign, PartsDistribute, PartsSelectionMode,
};
use ares_core::{ConfigOverrides, CoordinateType, PlaterSession, ScaleEdit};
use ares_wasm::PlaterSession as WasmSession;

use super::super::align_parts::{offset as volume_offset, parts_session};
use super::{about_z, assert_plate_like_native, load, rotation_about_offset};
use crate::runner::repo_root;

const SIBLINGS: &str = "tests/parity/plater-scale/two-instances.3mf";

fn assert_at(
    session: &PlaterSession,
    (object, instance): (usize, usize),
    linear: &[[[f64; 3]; 3]],
    offset: [f64; 3],
) {
    let actual = session
        .instance_transform(object, instance)
        .unwrap()
        .to_column_major();
    let expected = rotation_about_offset(linear, offset);
    for (index, (a, b)) in actual.iter().zip(expected).enumerate() {
        assert!(
            (a - b).abs() < 1e-9,
            "instance {instance} [{index}]: {a:?} != {b:?}"
        );
    }
}

fn assert_offsets(session: &PlaterSession, expected: [[f64; 3]; 3]) {
    for (volume, want) in expected.into_iter().enumerate() {
        let got = volume_offset(session, volume);
        assert!(
            got.iter().zip(want).all(|(a, b)| (a - b).abs() < 1e-9),
            "vol {volume}: {got:?} != {want:?}"
        );
    }
}

#[test]
fn plater_object_align_first_copy_is_lowest_index_not_click_order() {
    let mut session = load(SIBLINGS);
    // Only copy 0 turns; pair passed with copy 1 first must still use copy 0's frame.
    session
        .rotate_instance(0, 0, [0.0, 0.0, FRAC_PI_6])
        .unwrap();
    session
        .align_instances(
            &[(0, 1), (0, 0)],
            AlignType::XMin,
            AlignParent::Selection,
            CoordinateType::Object,
        )
        .unwrap();
    assert_at(&session, (0, 0), &[about_z(30.0)], [90.0, 110.0, 5.0]);
    assert_at(
        &session,
        (0, 1),
        &[],
        [101.58493649053888, 93.59455543377231, 5.0],
    );
}

#[test]
fn plater_object_align_empty_selection_is_refused() {
    let mut session = load(SIBLINGS);
    assert!(
        session
            .align_instances(
                &[],
                AlignType::XMin,
                AlignParent::Plate,
                CoordinateType::World
            )
            .is_err()
    );
    assert!(
        session
            .align_instances(
                &[],
                AlignType::XMin,
                AlignParent::Selection,
                CoordinateType::Object
            )
            .is_err()
    );
    let input = std::fs::read(repo_root().join(SIBLINGS)).unwrap();
    let mut wasm = WasmSession::from_bytes(input, "two.3mf".to_owned()).unwrap();
    assert!(wasm.align_instances("[]", 2, 1, "world").is_err());
    assert!(wasm.distribute_instances("[]", 0, "world").is_err());
    assert!(wasm.save_project(None, None, None).is_ok());
}

#[test]
fn plater_object_align_scaled_mirrored_first_copy_uses_mirror_axis() {
    let mut session = load(SIBLINGS);
    session.mirror(0, 0, 0).unwrap();
    session
        .set_size(
            0,
            0,
            ScaleEdit {
                axis: 0,
                value: 15.0,
                uniform: false,
            },
            CoordinateType::Object,
        )
        .unwrap();
    session.translate_instance(0, 1, [0.0, 20.0, 0.0]).unwrap();
    let linear = [[-1.5, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];
    session
        .align_instances(
            &[(0, 0), (0, 1)],
            AlignType::XMin,
            AlignParent::Selection,
            CoordinateType::Object,
        )
        .unwrap();
    assert_at(&session, (0, 0), &[linear], [130.0, 110.0, 5.0]);
    assert_at(&session, (0, 1), &[linear], [130.0, 130.0, 5.0]);
    assert_plate_like_native("align-scaled-mirrored-object-xmin", &mut session, 1);
}

#[test]
fn plater_object_align_instance_parts_selection() {
    let mut session = parts_session();
    session
        .rotate_instance(0, 0, [0.0, 0.0, FRAC_PI_6])
        .unwrap();
    session
        .align_parts(
            (0, 0),
            &[0, 2],
            PartsSelectionMode::Instance,
            PartsAlign {
                align_type: AlignType::XCenter,
                parent: AlignParent::Selection,
                coordinates: CoordinateType::Object,
            },
        )
        .unwrap();
    assert_offsets(
        &session,
        [[0.0, -20.0, -4.0], [-10.0, 0.0, 4.0], [0.0, 20.0, 0.0]],
    );
    let mut distributed = parts_session();
    distributed
        .rotate_instance(0, 0, [0.0, 0.0, FRAC_PI_6])
        .unwrap();
    distributed
        .distribute_parts(
            (0, 0),
            &[0, 1, 2],
            PartsSelectionMode::Instance,
            PartsDistribute {
                distribute_type: DistributeType::X,
                coordinates: CoordinateType::Object,
            },
        )
        .unwrap();
    assert_offsets(
        &distributed,
        [[-25.0, -20.0, -4.0], [0.0, 0.0, 4.0], [25.0, 20.0, 0.0]],
    );
    let oracle = distributed
        .save_project(&ConfigOverrides::default())
        .unwrap();
    super::assert_oracle_like_native(
        "align-parts-instance-selection",
        &mut distributed,
        oracle,
        1,
    );
}
