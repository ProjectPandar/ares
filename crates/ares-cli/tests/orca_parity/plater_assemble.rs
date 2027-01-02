//! Assemble (`ObjectList::merge(true)`, `docs/architecture/web-plate-assemble.md`).
//! Native slices the saved project and Ares slices the same file.

use ares_core::{ConfigOverrides, PlaterSession};

use super::{assert_oracle_like_native, load};

const TWO_OBJECTS: &str = "tests/parity/planar-cut/align-front-two-objects.3mf";
const TWO_INSTANCE: &str = "tests/parity/planar-cut/clone-two-instance.3mf";
const FILAMENT_MODIFIER: &str = "tests/parity/planar-cut/assemble-filament-modifier.3mf";
const FILAMENT_BLOCKER: &str = "tests/parity/planar-cut/assemble-filament-blocker.3mf";
const LAYER_RANGES_OVERLAP: &str = "tests/parity/planar-cut/assemble-layer-ranges.3mf";
const MODIFIER_BOUNDS: &str = "tests/parity/planar-cut/assemble-modifier-bounds.3mf";

fn offset(session: &PlaterSession, object: usize, instance: usize) -> [f64; 3] {
    let matrix = session
        .instance_transform(object, instance)
        .unwrap()
        .to_column_major();
    [matrix[12], matrix[13], matrix[14]]
}

fn assert_saved_like_native(label: &str, session: &PlaterSession, plate: u32) {
    let saved = session.save_project(&ConfigOverrides::default()).unwrap();
    let mut reloaded = PlaterSession::load(saved.clone()).unwrap();
    assert_oracle_like_native(label, &mut reloaded, saved, plate);
}

#[test]
fn assembling_two_objects_slices_like_native_on_the_saved_project() {
    let mut session = load(TWO_OBJECTS);
    session.assemble(&[0, 1], &[]).unwrap();
    assert_eq!(session.project().objects().len(), 1);
    assert_eq!(session.project().objects()[0].name(), "Assembly");
    assert_eq!(offset(&session, 0, 0), [140.0, 65.0, 6.0]);
    assert_saved_like_native("assemble-two-objects", &session, 1);
}

#[test]
fn assembling_one_instance_slices_like_native_on_the_saved_project() {
    let mut session = load(TWO_INSTANCE);
    session.assemble(&[], &[(0, 1)]).unwrap();
    assert_eq!(session.project().objects().len(), 2);
    assert_eq!(session.project().objects()[0].instances().len(), 1);
    assert_eq!(session.project().objects()[1].name(), "Assembly");
    assert_eq!(offset(&session, 1, 0), [200.0, 80.0, 6.0]);
    assert_saved_like_native("assemble-one-instance", &session, 1);
}

#[test]
fn assembling_part_and_modifier_sets_the_back_volume_filament_like_native() {
    let mut session = load(FILAMENT_MODIFIER);
    session.assemble(&[0, 1], &[]).unwrap();
    let volumes = session.project().objects()[0].volumes();
    assert_eq!(
        volumes
            .iter()
            .map(|volume| volume.filament())
            .collect::<Vec<_>>(),
        vec![Some(1), Some(2), Some(2)]
    );
    assert_saved_like_native("assemble-filament-modifier", &session, 1);
}

#[test]
fn assembling_part_and_support_blocker_sets_the_back_volume_filament_like_native() {
    let mut session = load(FILAMENT_BLOCKER);
    session.assemble(&[0, 1], &[]).unwrap();
    let volumes = session.project().objects()[0].volumes();
    assert_eq!(
        volumes
            .iter()
            .map(|volume| volume.filament())
            .collect::<Vec<_>>(),
        vec![Some(1), Some(2), Some(2)]
    );
    assert_saved_like_native("assemble-filament-blocker", &session, 1);
}

#[test]
fn assembling_overlapping_layer_ranges_slices_like_native_on_the_saved_project() {
    let mut session = load(LAYER_RANGES_OVERLAP);
    session.assemble(&[0, 1], &[]).unwrap();
    let ranges = session.project().objects()[0].layer_config_ranges();
    assert_eq!(
        ranges
            .iter()
            .map(|range| (range.min_z(), range.max_z()))
            .collect::<Vec<_>>(),
        vec![(2.0, 6.0), (5.0, 8.0)]
    );
    assert_saved_like_native("assemble-layer-ranges-overlap", &session, 1);
}

#[test]
fn assembling_a_rotated_nonuniformly_scaled_member_slices_like_native_on_the_saved_project() {
    let mut session = load(TWO_OBJECTS);
    session.rotate_instance(1, 0, [0.0, 0.0, 0.4]).unwrap();
    session.scale_instance(1, 0, [1.4, 0.8, 1.1]).unwrap();
    session.assemble(&[0, 1], &[]).unwrap();
    assert_eq!(session.project().objects().len(), 1);
    assert_saved_like_native("assemble-rotated-scaled-member", &session, 1);
}

#[test]
fn assembling_a_modifier_outside_the_parts_slices_like_native_on_the_saved_project() {
    let mut session = load(MODIFIER_BOUNDS);
    session.assemble(&[0, 1], &[]).unwrap();
    let matrix = session.instance_transform(0, 0).unwrap().to_column_major();
    assert_eq!([matrix[12], matrix[13], matrix[14]], [95.0, 71.5, 2.5]);
    assert_saved_like_native("assemble-modifier-bounds", &session, 1);
}

#[test]
fn assembling_two_objects_slices_live_like_native() {
    let mut session = load(TWO_OBJECTS);
    session.assemble(&[0, 1], &[]).unwrap();
    let saved = session.save_project(&ConfigOverrides::default()).unwrap();
    assert_oracle_like_native("assemble-two-objects-live", &mut session, saved, 1);
}
