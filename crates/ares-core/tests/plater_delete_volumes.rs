//! `ObjectList::del_subobject_from_object` / `delete_from_model_and_list`
//! (`GUI_ObjectList.cpp:3037-3090,4542-4611`, v2.5.5): delete selected volumes highest
//! index first, refuse the last solid part, and restore all volumes through one snapshot.

use ares_core::{PlaterSession, SliceError};

const THREE_PARTS: &[u8] = include_bytes!(
    "../../../tests/parity/belt-placement/ir3-v2-multipart-three-parts-one-slot.3mf"
);

#[test]
fn deleting_two_of_three_parts_and_undo_restores_all() {
    let mut session = PlaterSession::load(THREE_PARTS.to_vec()).unwrap();
    assert_eq!(session.project().objects()[0].volumes().len(), 3);
    let before = session.snapshot();
    session.delete_volumes(0, &[0, 2]).unwrap();
    let left = session.project().objects()[0].volumes();
    assert_eq!(left.len(), 1);
    assert_eq!(
        left[0].id(),
        session.snapshot().project().objects()[0].volumes()[0].id()
    );
    session.load_snapshot(&before);
    assert_eq!(session.project().objects()[0].volumes().len(), 3);
}

#[test]
fn deleting_the_last_solid_part_is_refused_without_a_change() {
    let mut session = PlaterSession::load(THREE_PARTS.to_vec()).unwrap();
    session.delete_volumes(0, &[0, 1]).unwrap();
    let before = session.snapshot();
    let error = session.delete_volumes(0, &[0]).unwrap_err();
    assert!(
        matches!(error, SliceError::InvalidInput(ref message) if message == "Deleting the last solid part is not allowed.")
    );
    assert_eq!(session.project().objects()[0].volumes().len(), 1);
    assert_eq!(
        session.project().objects()[0].volumes()[0].id(),
        before.project().objects()[0].volumes()[0].id()
    );
}
