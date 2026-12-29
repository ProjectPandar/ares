//! Edit menu "Duplicate Current Plate" (`PartPlateList::duplicate_plate`,
//! `PartPlate.cpp:6712-6737`): copied objects, fresh ids, plate offset and
//! saved slicing like Native.

use ares_core::{ConfigOverrides, PlaterSession};

use super::{TWO_PLATES, assert_oracle_like_native, load};

fn matrix(session: &PlaterSession, object: usize, instance: usize) -> [f64; 4] {
    let matrix = session
        .instance_transform(object, instance)
        .unwrap()
        .to_column_major();
    [matrix[12], matrix[13], matrix[14], matrix[15]]
}

#[test]
fn duplicate_current_plate_copies_objects_shifts_them_and_slices_like_native() {
    let mut session = load(TWO_PLATES);
    let before_plates = session.plates();
    let before_objects = session.project().objects().len();
    let source = before_plates[0].instances.clone();
    assert!(!source.is_empty());
    let new_index = session.duplicate_plate().unwrap();
    assert_eq!(new_index, before_plates.len());
    let after = session.plates();
    assert_eq!(after.len(), before_plates.len() + 1);
    let clones: Vec<(usize, usize)> = after[new_index].instances.clone();
    assert_eq!(clones.len(), source.len());
    let offset = [
        after[new_index].origin[0] - before_plates[0].origin[0],
        after[new_index].origin[1] - before_plates[0].origin[1],
    ];
    for (position, &(source_object, source_instance)) in source.iter().enumerate() {
        let (clone_object, clone_instance) = clones[position];
        assert_eq!(clone_object, before_objects + position);
        let original = &session.project().objects()[source_object];
        let clone = &session.project().objects()[clone_object];
        assert_eq!(clone.name(), original.name());
        assert_eq!(clone.instances().len(), original.instances().len());
        assert_eq!(clone.volumes().len(), original.volumes().len());
        assert_ne!(clone.id(), original.id());
        assert_ne!(clone.volumes()[0].id(), original.volumes()[0].id());
        let before = matrix(&session, source_object, source_instance);
        let copied = matrix(&session, clone_object, clone_instance);
        assert!((copied[0] - (before[0] + offset[0])).abs() < 1e-6);
        assert!((copied[1] - (before[1] + offset[1])).abs() < 1e-6);
        assert!((copied[2] - before[2]).abs() < 1e-6);
    }
    let saved = session.save_project(&ConfigOverrides::default()).unwrap();
    let reopened = PlaterSession::load(saved.clone()).unwrap();
    assert_oracle_like_native("duplicate-plate", &reopened, saved, 3);
}

#[test]
fn duplicate_current_plate_clones_once_per_instance_pair() {
    let mut session = load(TWO_PLATES);
    session.increase_instances(0, 1).unwrap();
    let before_objects = session.project().objects().len();
    let source = session.plates()[0].instances.clone();
    assert_eq!(source.len(), 2);
    let new_index = session.duplicate_plate().unwrap();
    let clones = session.plates()[new_index].instances.clone();
    assert_eq!(clones.len(), 4);
    let instances = session.project().objects()[0].instances().len();
    assert_eq!(instances, 2);
    for (position, &(object, _)) in clones.iter().enumerate() {
        assert_eq!(object, before_objects + position / instances);
    }
}
