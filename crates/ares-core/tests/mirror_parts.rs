//! `Selection::mirror` in Volume mode (`Selection.cpp:1716-1720`) through
//! `PlaterSession::mirror_parts`: one part mirrors about its own origin, several about the centre
//! of their common box; unselected parts and the instance stay.

use ares_core::{CoordinateType, PlaterSession, SelectionKey};

const THREE_PARTS: &[u8] = include_bytes!("../../../tests/parity/object-list-order/b-input.3mf");

fn key(volume: usize) -> SelectionKey {
    SelectionKey {
        object: 0,
        volume,
        instance: 0,
    }
}

#[test]
fn mirror_parts_mirrors_the_selected_parts_about_their_common_centre() {
    let mut session = PlaterSession::load(THREE_PARTS.to_vec()).unwrap();
    let keys = [key(0), key(1)];
    let union_before = session
        .selection_geometry(&keys, CoordinateType::World)
        .unwrap();
    let part0_before = session
        .selection_geometry(&[key(0)], CoordinateType::World)
        .unwrap();
    let part1_before = session
        .selection_geometry(&[key(1)], CoordinateType::World)
        .unwrap();
    let part2_before = session
        .selection_geometry(&[key(2)], CoordinateType::World)
        .unwrap();
    let instance_before = session.instance_transform(0, 0).unwrap().to_column_major();

    session.mirror_parts(&keys, 0).unwrap();
    let union_after = session
        .selection_geometry(&keys, CoordinateType::World)
        .unwrap();
    let part0_after = session
        .selection_geometry(&[key(0)], CoordinateType::World)
        .unwrap();
    let part1_after = session
        .selection_geometry(&[key(1)], CoordinateType::World)
        .unwrap();
    let part2_after = session
        .selection_geometry(&[key(2)], CoordinateType::World)
        .unwrap();
    let instance_after = session.instance_transform(0, 0).unwrap().to_column_major();

    let c = union_before.center[0];
    for (before, after) in [(&part0_before, &part0_after), (&part1_before, &part1_after)] {
        assert!((after.center[0] - (2.0 * c - before.center[0])).abs() < 1e-6);
        assert!((after.center[1] - before.center[1]).abs() < 1e-6);
        assert!((after.center[2] - before.center[2]).abs() < 1e-6);
        assert!((after.size[0] - before.size[0]).abs() < 1e-6);
        assert!((after.size[1] - before.size[1]).abs() < 1e-6);
        assert!((after.size[2] - before.size[2]).abs() < 1e-6);
    }
    assert!((union_after.center[0] - c).abs() < 1e-6);
    assert_eq!(
        part2_after.center, part2_before.center,
        "unselected part moved"
    );
    assert_eq!(
        part2_after.size, part2_before.size,
        "unselected part resized"
    );
    assert_eq!(
        instance_after, instance_before,
        "the instance matrix changed"
    );

    session.mirror_parts(&keys, 0).unwrap();
    let part0_back = session
        .selection_geometry(&[key(0)], CoordinateType::World)
        .unwrap();
    let part1_back = session
        .selection_geometry(&[key(1)], CoordinateType::World)
        .unwrap();
    assert!((part0_back.center[0] - part0_before.center[0]).abs() < 1e-6);
    assert!((part0_back.center[1] - part0_before.center[1]).abs() < 1e-6);
    assert!((part0_back.center[2] - part0_before.center[2]).abs() < 1e-6);
    assert!((part1_back.center[0] - part1_before.center[0]).abs() < 1e-6);
    assert!((part1_back.center[1] - part1_before.center[1]).abs() < 1e-6);
    assert!((part1_back.center[2] - part1_before.center[2]).abs() < 1e-6);
}

#[test]
fn mirror_parts_mirrors_one_part_about_its_own_origin() {
    let mut session = PlaterSession::load(THREE_PARTS.to_vec()).unwrap();
    let keys = [key(0)];
    let before = session
        .selection_geometry(&keys, CoordinateType::World)
        .unwrap();
    session.mirror_parts(&keys, 0).unwrap();
    let after = session
        .selection_geometry(&keys, CoordinateType::World)
        .unwrap();
    assert!((after.center[0] - before.center[0]).abs() < 1e-6);
    assert!((after.center[1] - before.center[1]).abs() < 1e-6);
    assert!((after.center[2] - before.center[2]).abs() < 1e-6);
    assert_eq!(after.size, before.size);
    session.mirror_parts(&keys, 0).unwrap();
    let back = session
        .selection_geometry(&keys, CoordinateType::World)
        .unwrap();
    assert!((back.center[0] - before.center[0]).abs() < 1e-6);
    assert!((back.center[1] - before.center[1]).abs() < 1e-6);
    assert!((back.center[2] - before.center[2]).abs() < 1e-6);
}
