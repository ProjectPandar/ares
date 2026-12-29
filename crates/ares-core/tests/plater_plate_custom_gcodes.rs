//! Plate custom G-codes after deleting a plate and undoing it
//! (`PartPlateList::delete_plate` and `remap_custom_gcodes`, `PartPlate.cpp:6763-6790,
//! 7137-7200`; undo/redo `Plater.cpp:15479-15535` at v2.5.5).

use ares_core::PlaterSession;

const TWO_PLATES: &[u8] =
    include_bytes!("../../../tests/parity/custom-gcode-overview/two-plates.3mf");

#[test]
fn deleting_a_plate_moves_later_custom_gcodes_with_it() {
    let mut session = PlaterSession::load(TWO_PLATES.to_vec()).unwrap();
    let first = session.plate_custom_gcodes(0).unwrap();
    let second = session.plate_custom_gcodes(1).unwrap();
    assert_eq!(first.gcodes.len(), 9);
    assert_eq!(second.gcodes.len(), 3);
    let snapshot = session.snapshot();
    assert!(session.delete_plate(0));
    assert_eq!(session.plate_custom_gcodes(0).unwrap(), second);
    session.load_snapshot(&snapshot);
    assert_eq!(session.plate_custom_gcodes(0).unwrap(), first);
    assert_eq!(session.plate_custom_gcodes(1).unwrap(), second);
}
