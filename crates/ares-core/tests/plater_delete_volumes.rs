//! `ObjectList::del_subobject_from_object` / `delete_from_model_and_list`
//! (`GUI_ObjectList.cpp:3037-3090,4542-4611`, v2.5.5): delete selected volumes highest
//! index first, refuse the last solid part, and restore all volumes through one snapshot.

use ares_core::{
    ConfigOverrides, CutDowel, CutDowelShape, DeleteVolumeOutcome, FilamentTarget, PlaterSession,
    ProjectVolumeType, SliceError, Transform3d,
};

const THREE_PARTS: &[u8] = include_bytes!(
    "../../../tests/parity/belt-placement/ir3-v2-multipart-three-parts-one-slot.3mf"
);
/// Object 0 is one solid part; object 1 has two.
const ONE_AND_TWO: &[u8] = include_bytes!(
    "../../../tests/parity/belt-placement/ir3-v2-distinct-objects-multipart-two-slots.3mf"
);
/// Object parts: 2, 2, 1.
const THREE_OBJECTS: &[u8] =
    include_bytes!("../../../tests/parity/by-object-first-layer-order/three-object-pool.3mf");
const CUT_CUBE: &[u8] = include_bytes!("../../../tests/parity/h2c-startup-hotend.3mf");

#[test]
fn deleting_two_of_three_parts_and_undo_restores_all() {
    let mut session = PlaterSession::load(THREE_PARTS.to_vec()).unwrap();
    assert_eq!(session.project().objects()[0].volumes().len(), 3);
    let before = session.snapshot();
    session.delete_volume(0, 2).unwrap();
    session.delete_volume(0, 0).unwrap();
    let left = session.project().objects()[0].volumes();
    assert_eq!(left.len(), 1);
    session.load_snapshot(&before);
    assert_eq!(session.project().objects()[0].volumes().len(), 3);
}

#[test]
fn deleting_the_last_solid_part_is_refused_without_a_change() {
    let mut session = PlaterSession::load(THREE_PARTS.to_vec()).unwrap();
    session.delete_volume(0, 1).unwrap();
    let id = session.project().objects()[0].volumes()[0].id();
    let outcome = session.delete_volume(0, 0).unwrap();
    assert_eq!(outcome, DeleteVolumeOutcome::LastSolidPart);
    assert_eq!(session.project().objects()[0].volumes().len(), 1);
    assert_eq!(session.project().objects()[0].volumes()[0].id(), id);
}

#[test]
fn the_only_part_left_gives_its_matrix_to_the_instance() {
    let mut session = PlaterSession::load(THREE_PARTS.to_vec()).unwrap();
    session.delete_volume(0, 2).unwrap();
    session.delete_volume(0, 0).unwrap();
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
    session.delete_volume(0, 2).unwrap();
    session.delete_volume(0, 0).unwrap();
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

#[test]
fn canvas_deletion_stops_at_a_refusal_and_keeps_earlier_deletions() {
    let mut session = PlaterSession::load(ONE_AND_TWO.to_vec()).unwrap();
    assert_eq!(session.project().objects()[0].volumes().len(), 1);
    assert_eq!(session.project().objects()[1].volumes().len(), 2);
    let outcome = session
        .delete_selected_volumes(&[(0, 0), (1, 0), (1, 1)])
        .unwrap();
    assert_eq!(outcome, DeleteVolumeOutcome::LastSolidPart);
    assert_eq!(session.project().objects()[0].volumes().len(), 1);
    assert_eq!(session.project().objects()[1].volumes().len(), 1);
}

#[test]
fn list_rows_skip_a_refusal_and_continue() {
    let mut session = PlaterSession::load(THREE_OBJECTS.to_vec()).unwrap();
    let counts = |session: &PlaterSession| {
        session
            .project()
            .objects()
            .iter()
            .map(|object| object.volumes().len())
            .collect::<Vec<_>>()
    };
    assert_eq!(counts(&session), vec![2, 2, 1]);
    let outcomes = session
        .delete_volume_rows(&[(0, 1), (2, 0), (1, 1)])
        .unwrap();
    assert_eq!(
        outcomes
            .into_iter()
            .map(|(_, outcome)| outcome)
            .collect::<Vec<_>>(),
        vec![
            DeleteVolumeOutcome::Deleted,
            DeleteVolumeOutcome::LastSolidPart,
            DeleteVolumeOutcome::Deleted
        ]
    );
    assert_eq!(counts(&session), vec![1, 1, 1]);
}

#[test]
fn all_parts_selected_from_canvas_delete_the_object_and_undo_restores_it() {
    let mut session = PlaterSession::load(THREE_PARTS.to_vec()).unwrap();
    let before = session.snapshot();
    let outcome = session
        .delete_selected_volumes(&[(0, 0), (0, 1), (0, 2)])
        .unwrap();
    assert_eq!(outcome, DeleteVolumeOutcome::Deleted);
    assert!(session.project().objects().is_empty());
    session.load_snapshot(&before);
    assert_eq!(session.project().objects()[0].volumes().len(), 3);
}

fn cut_connector_volume(session: &mut PlaterSession) -> (usize, usize) {
    let center = {
        let object = &session.project().objects()[0];
        let instance = object.instances()[0].transform();
        let volume = &object.volumes()[0];
        let matrix = instance.then(volume.transform());
        let mut min = [f64::MAX; 3];
        let mut max = [f64::MIN; 3];
        for vertex in volume.mesh().vertices() {
            let point = matrix.transform_point(*vertex);
            for (axis, value) in [point.x, point.y, point.z].into_iter().enumerate() {
                min[axis] = min[axis].min(value);
                max[axis] = max[axis].max(value);
            }
        }
        [
            (min[0] + max[0]) / 2.0,
            (min[1] + max[1]) / 2.0,
            (min[2] + max[2]) / 2.0,
        ]
    };
    session
        .cut_with_dowel(
            (0, 0),
            center[2],
            CutDowel {
                center: [center[0], center[1]],
                radius: 1.0,
                depth_per_side: 1.0,
                radius_tolerance: 0.1,
                height_tolerance: 0.1,
                shape: CutDowelShape::Square,
                z_angle: 0.0,
            },
        )
        .unwrap();
    let object = session
        .project()
        .objects()
        .iter()
        .position(|object| object.is_cut())
        .expect("a cut object");
    let volume = session.project().objects()[object]
        .volumes()
        .iter()
        .position(|volume| volume.is_cut_connector())
        .expect("a connector");
    (object, volume)
}

#[test]
fn a_cut_object_connector_is_refused_and_leaves_the_object_unchanged() {
    let mut session = PlaterSession::load(CUT_CUBE.to_vec()).unwrap();
    let (object, volume) = cut_connector_volume(&mut session);
    let before = session.save_project(&ConfigOverrides::default()).unwrap();
    let outcome = session.delete_volume(object, volume).unwrap();
    let kind = session.project().objects()[object].volumes()[volume].volume_type();
    assert_eq!(
        outcome,
        DeleteVolumeOutcome::PartOfCut {
            connector: true,
            solid: kind == ProjectVolumeType::ModelPart,
            negative: kind == ProjectVolumeType::NegativeVolume,
        }
    );
    let after = session.save_project(&ConfigOverrides::default()).unwrap();
    assert_eq!(before, after);
}
