//! `Selection::center` in Volume mode (`Selection.cpp:543-555, 1250-1281`) through
//! `PlaterSession::center_parts`: selected parts move together onto the current plate centre,
//! z and the instances stay, unselected parts stay.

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
fn center_parts_moves_the_selected_parts_to_the_plate_centre() {
    let mut session = PlaterSession::load(THREE_PARTS.to_vec()).unwrap();
    let keys = [key(0), key(1)];
    let before = session
        .selection_geometry(&keys, CoordinateType::World)
        .unwrap();
    let part2_before = session
        .selection_geometry(&[key(2)], CoordinateType::World)
        .unwrap();
    let instance_before = session.instance_transform(0, 0).unwrap().to_column_major();

    session.center_parts(&keys).unwrap();
    let after = session
        .selection_geometry(&keys, CoordinateType::World)
        .unwrap()
        .center;
    let part2_after = session
        .selection_geometry(&[key(2)], CoordinateType::World)
        .unwrap()
        .center;
    let instance_after = session.instance_transform(0, 0).unwrap().to_column_major();

    assert!((after[0] - 128.0).abs() < 1e-6, "{after:?}");
    assert!((after[1] - 128.0).abs() < 1e-6, "{after:?}");
    assert!(
        (after[2] - before.center[2]).abs() < 1e-6,
        "z moved: {after:?} vs {before:?}"
    );
    assert!((part2_after[0] - part2_before.center[0]).abs() < 1e-6);
    assert!((part2_after[1] - part2_before.center[1]).abs() < 1e-6);
    assert!((part2_after[2] - part2_before.center[2]).abs() < 1e-6);
    assert_eq!(
        instance_after, instance_before,
        "the instance matrix changed"
    );
}
