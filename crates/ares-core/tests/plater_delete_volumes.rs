//! `ObjectList::del_subobject_from_object` / `delete_from_model_and_list`
//! (`GUI_ObjectList.cpp:3037-3090,4542-4611`, v2.5.5): delete selected volumes highest
//! index first, refuse the last solid part, and restore all volumes through one snapshot.

use ares_core::{FilamentTarget, PlaterSession, SliceError, Transform3d};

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
    session.load_snapshot(&before);
    assert_eq!(session.project().objects()[0].volumes().len(), 3);
}

#[test]
fn deleting_the_last_solid_part_is_refused_without_a_change() {
    let mut session = PlaterSession::load(THREE_PARTS.to_vec()).unwrap();
    session.delete_volumes(0, &[0, 1]).unwrap();
    let id = session.project().objects()[0].volumes()[0].id();
    let error = session.delete_volumes(0, &[0]).unwrap_err();
    assert!(
        matches!(error, SliceError::InvalidInput(ref message) if message == "Deleting the last solid part is not allowed.")
    );
    assert_eq!(session.project().objects()[0].volumes().len(), 1);
    assert_eq!(session.project().objects()[0].volumes()[0].id(), id);
}

#[test]
fn the_only_part_left_gives_its_matrix_to_the_instance() {
    let mut session = PlaterSession::load(THREE_PARTS.to_vec()).unwrap();
    session.delete_volumes(0, &[0, 2]).unwrap();
    let object = &session.project().objects()[0];
    assert_eq!(object.volumes().len(), 1);
    assert_eq!(object.volumes()[0].transform(), Transform3d::IDENTITY);
    let corner = object.instances()[0]
        .transform()
        .transform_point(*object.volumes()[0].mesh().vertices().first().unwrap());
    assert_eq!((corner.x, corner.y, corner.z), (157.0, 106.0, 0.0));
}

#[test]
fn the_only_part_left_gives_its_settings_to_the_object() {
    let mut session = PlaterSession::load(THREE_PARTS.to_vec()).unwrap();
    session
        .set_volume_option(0, 1, "wall_loops", Some("5"))
        .unwrap();
    let object_id = session.project().objects()[0].id();
    let part_id = session.project().objects()[0].volumes()[1].id();
    session
        .set_filament(
            &[FilamentTarget {
                object: object_id,
                volume: Some(part_id),
            }],
            (2, 4),
        )
        .unwrap();
    session.delete_volumes(0, &[0, 2]).unwrap();
    let object = &session.project().objects()[0];
    assert_eq!(
        session
            .project()
            .object_config(0)
            .get("wall_loops")
            .map(String::as_str),
        Some("5")
    );
    assert_eq!(object.filament(), Some(2));
    let part_options = session.project().volume_options(0, 0);
    assert!(!part_options.contains_key("wall_loops"));
    assert_eq!(object.volumes()[0].filament(), None);
}
