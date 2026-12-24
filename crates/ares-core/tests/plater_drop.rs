//! `docs/architecture/2026-12-12-plater-drop.md`: selection-level Drop in instance and volume mode.

use ares_core::{PlaterSession, SliceError};

const TWO_FLOATING: &[u8] =
    include_bytes!("../../../tests/parity/planar-cut/drop-two-floating.3mf");
const TWO_AUTO: &[u8] = include_bytes!("../../../tests/parity/planar-cut/drop-two-auto.3mf");
const TWO_INSTANCE: &[u8] =
    include_bytes!("../../../tests/parity/planar-cut/drop-two-instance.3mf");
const PARTS: &[u8] = include_bytes!("../../../tests/parity/planar-cut/drop-parts.3mf");
const PARTS_INSTANCES: &[u8] =
    include_bytes!("../../../tests/parity/planar-cut/drop-parts-instances.3mf");
const GROUNDED: &[u8] =
    include_bytes!("../../../tests/parity/planar-cut/align-front-two-objects.3mf");

fn load(bytes: &[u8]) -> PlaterSession {
    PlaterSession::load(bytes.to_vec()).unwrap()
}

fn instance_z(session: &PlaterSession, object: usize, instance: usize) -> f64 {
    session
        .instance_transform(object, instance)
        .unwrap()
        .to_column_major()[14]
}

fn volume_z_range(
    session: &PlaterSession,
    (object, instance): (usize, usize),
    volume: usize,
) -> (f64, f64) {
    let item = &session.project().objects()[object];
    let matrix = item.instances()[instance]
        .transform()
        .then(item.volumes()[volume].transform());
    let mut min_z = f64::MAX;
    let mut max_z = f64::MIN;
    for vertex in item.volumes()[volume].mesh().vertices() {
        let z = matrix.transform_point(*vertex).z;
        min_z = min_z.min(z);
        max_z = max_z.max(z);
    }
    (min_z, max_z)
}

#[test]
fn dropping_several_objects_preserves_relative_height_when_auto_drop_is_off() {
    let mut session = load(TWO_FLOATING);
    assert_eq!(instance_z(&session, 0, 0), 26.0);
    assert_eq!(instance_z(&session, 1, 0), 31.0);
    session.drop_instances(&[(0, 0), (1, 0)]).unwrap();
    assert_eq!(instance_z(&session, 0, 0), 6.0);
    assert_eq!(instance_z(&session, 1, 0), 11.0);
}

#[test]
fn dropping_several_objects_grounds_each_instance_when_auto_drop_is_on() {
    let mut session = load(TWO_AUTO);
    session.drop_instances(&[(0, 0), (1, 0)]).unwrap();
    assert_eq!(instance_z(&session, 0, 0), 6.0);
    assert_eq!(instance_z(&session, 1, 0), 6.0);
}

#[test]
fn dropping_one_instance_syncs_the_other_instance_z() {
    let mut session = load(TWO_INSTANCE);
    assert_eq!(instance_z(&session, 0, 0), 26.0);
    assert_eq!(instance_z(&session, 0, 1), 31.0);
    session.drop_instances(&[(0, 0)]).unwrap();
    assert_eq!(instance_z(&session, 0, 0), 6.0);
    assert_eq!(instance_z(&session, 0, 1), 6.0);
}

#[test]
fn dropping_one_object_grounds_another_floating_auto_drop_object() {
    let mut session = load(TWO_FLOATING);
    session.set_auto_drop(&[0, 1], true).unwrap();
    session.drop_instances(&[(0, 0)]).unwrap();
    assert_eq!(instance_z(&session, 0, 0), 6.0);
    assert_eq!(instance_z(&session, 1, 0), 6.0);
}

#[test]
fn dropping_a_part_moves_only_the_selected_volume() {
    let mut session = load(PARTS);
    let instance_before = instance_z(&session, 0, 0);
    let (part_before, _) = volume_z_range(&session, (0, 0), 0);
    let (modifier_before, modifier_max_before) = volume_z_range(&session, (0, 0), 1);
    assert!(part_before > 0.0);
    assert_eq!(part_before, modifier_before);

    session.drop_parts(&[(0, 0, 0)]).unwrap();
    assert_eq!(instance_z(&session, 0, 0), instance_before);
    let (part_after, _) = volume_z_range(&session, (0, 0), 0);
    let (modifier_after, modifier_max_after) = volume_z_range(&session, (0, 0), 1);
    assert!((part_after - 0.0).abs() < 1e-9);
    assert!((modifier_after - modifier_before).abs() < 1e-9);
    assert!((modifier_max_after - modifier_max_before).abs() < 1e-9);
}

#[test]
fn dropping_multiple_parts_uses_the_selection_minimum() {
    let mut session = load(PARTS);
    let (part_before, _) = volume_z_range(&session, (0, 0), 0);
    let (modifier_before, _) = volume_z_range(&session, (0, 0), 1);
    session.drop_parts(&[(0, 0, 0), (0, 0, 1)]).unwrap();
    let (part_after, _) = volume_z_range(&session, (0, 0), 0);
    let (modifier_after, _) = volume_z_range(&session, (0, 0), 1);
    assert!((part_after - (part_before - part_before.min(modifier_before))).abs() < 1e-9);
    assert!((modifier_after - (modifier_before - part_before.min(modifier_before))).abs() < 1e-9);
    assert!(part_after.abs() < 1e-9 || modifier_after.abs() < 1e-9);
}

#[test]
fn dropping_a_part_with_auto_drop_on_grounds_every_instance() {
    let mut session = load(PARTS_INSTANCES);
    let (part_before, _) = volume_z_range(&session, (0, 0), 0);
    assert_eq!(instance_z(&session, 0, 0), 20.0);
    assert_eq!(instance_z(&session, 0, 1), 20.0);

    // Dropping only the modifier moves the shared volume in both instances; the
    // model part is still above the bed, so do_move's scene-wide Auto-Drop loop
    // grounds both instances.
    session.drop_parts(&[(0, 0, 1)]).unwrap();
    assert_eq!(instance_z(&session, 0, 0), 0.0);
    assert_eq!(instance_z(&session, 0, 1), 0.0);
    for instance in 0..2 {
        let (part_min, _) = volume_z_range(&session, (0, instance), 0);
        let (modifier_min, _) = volume_z_range(&session, (0, instance), 1);
        assert!(part_min.abs() < 1e-9);
        assert!((modifier_min + part_before).abs() < 1e-9);
    }
}

#[test]
fn setting_auto_drop_for_several_parts_sets_the_object_flag_without_moving() {
    let mut session = load(PARTS);
    let before = (
        instance_z(&session, 0, 0),
        volume_z_range(&session, (0, 0), 0),
    );
    session.set_auto_drop(&[0], true).unwrap();
    assert!(session.project().objects()[0].instances()[0].auto_drop());
    assert_eq!(
        (
            instance_z(&session, 0, 0),
            volume_z_range(&session, (0, 0), 0)
        ),
        before
    );
}

#[test]
fn can_drop_reports_grounded_and_floating_selections() {
    let grounded = load(GROUNDED);
    assert!(!grounded.can_drop_instances(&[(0, 0)]).unwrap());
    assert!(!grounded.can_drop_instances(&[(0, 0), (1, 0)]).unwrap());

    let floating = load(TWO_FLOATING);
    assert!(floating.can_drop_instances(&[(0, 0)]).unwrap());
    assert!(floating.can_drop_instances(&[(0, 0), (1, 0)]).unwrap());

    let parts = load(PARTS);
    assert!(parts.can_drop_parts(&[(0, 0, 0)]).unwrap());
    let mut dropped = load(PARTS);
    dropped.drop_parts(&[(0, 0, 0)]).unwrap();
    assert!(!dropped.can_drop_parts(&[(0, 0, 0)]).unwrap());
}

#[test]
fn drop_selection_refuses_empty_and_invalid_targets() {
    let mut session = load(TWO_FLOATING);
    assert!(matches!(
        session.drop_instances(&[]),
        Err(SliceError::InvalidInput(_))
    ));
    assert!(matches!(
        session.drop_instances(&[(9, 0)]),
        Err(SliceError::InvalidInput(_))
    ));
    assert!(matches!(
        session.drop_parts(&[]),
        Err(SliceError::InvalidInput(_))
    ));
    assert!(matches!(
        session.drop_parts(&[(0, 0, 9)]),
        Err(SliceError::InvalidInput(_))
    ));
}
