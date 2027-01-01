//! "Set as An Individual Object" / "Set as Individual Objects"
//! (`GUI_Factories.cpp:983-1003` -> `ObjectList::split_instances` ->
//! `instances_to_separated_object(s)`, `GUI_ObjectList.cpp:6328-6416`):
//! one undo step, clone copies all object data, selected instances move to
//! new objects appended at the end, and a one-instance object is refused.

use ares_core::{ConfigOverrides, PaintChannel, PaintTool, PlaterSession};

const RANGES: &[u8] =
    include_bytes!("../../../tests/parity/object-layer-profiles/transform-group-ranges.3mf");
const SINGLE: &[u8] = include_bytes!("../../../tests/parity/planar-cut/clone-single.3mf");

fn session_with_three_instances() -> PlaterSession {
    let mut session = PlaterSession::load(RANGES.to_vec()).unwrap();
    session.delete_object(2).unwrap();
    session.delete_object(1).unwrap();
    session.increase_instances(0, 2).unwrap();
    session
        .set_object_option(0, "wall_loops", Some("5"))
        .unwrap();
    let (object_id, volume_id, hit) = {
        let object = &session.project().objects()[0];
        let volume = &object.volumes()[0];
        let triangle = volume.mesh().triangles()[3];
        let points = triangle.map(|index| volume.mesh().vertices()[index as usize]);
        let hit = [
            ((points[0].x + points[1].x + points[2].x) / 3.0) as f32,
            ((points[0].y + points[1].y + points[2].y) / 3.0) as f32,
            ((points[0].z + points[1].z + points[2].z) / 3.0) as f32,
        ];
        (object.id(), volume.id(), hit)
    };
    session
        .paint_facets(
            (object_id, volume_id),
            PaintChannel::Color,
            (3, hit),
            (PaintTool::Triangle, 1),
        )
        .unwrap();
    session
        .release_paint(object_id, PaintChannel::Color)
        .unwrap();
    assert_eq!(session.project().objects()[0].instances().len(), 3);
    assert!(
        !session.project().objects()[0]
            .layer_config_ranges()
            .is_empty()
    );
    session
}

fn transforms(session: &PlaterSession, object: usize) -> Vec<[f64; 16]> {
    session.project().objects()[object]
        .instances()
        .iter()
        .map(|instance| instance.transform().to_column_major())
        .collect()
}

#[test]
fn a_separating_the_second_instance_copies_the_object_and_keeps_order() {
    let mut session = session_with_three_instances();
    let old_transforms = transforms(&session, 0);
    let old_object = &session.project().objects()[0];
    let name = old_object.name().to_owned();
    let old_volume_ids = old_object
        .volumes()
        .iter()
        .map(|volume| volume.id())
        .collect::<Vec<_>>();
    let old_config = session.project().object_config(0);
    let old_ranges = old_object.layer_config_ranges().to_vec();
    assert!(old_object.is_painted(PaintChannel::Color));
    let before = session.snapshot();

    assert!(session.split_instances(0, &[1]).unwrap());
    assert_eq!(session.project().objects().len(), 2);
    assert_eq!(
        transforms(&session, 0),
        vec![old_transforms[0], old_transforms[2]]
    );
    assert_eq!(transforms(&session, 1), vec![old_transforms[1]]);
    let new_object = &session.project().objects()[1];
    assert_eq!(new_object.name(), name);
    assert_eq!(session.project().object_config(1), old_config);
    assert_eq!(new_object.layer_config_ranges(), old_ranges.as_slice());
    assert!(new_object.is_painted(PaintChannel::Color));
    assert_eq!(new_object.volumes().len(), old_volume_ids.len());
    for volume in new_object.volumes() {
        assert!(!old_volume_ids.contains(&volume.id()));
    }
    assert_eq!(session.project().objects()[0].name(), name);
    assert_eq!(session.project().object_config(0), old_config);
    assert_eq!(
        session.project().objects()[0].layer_config_ranges(),
        old_ranges.as_slice()
    );
    assert!(session.project().objects()[0].is_painted(PaintChannel::Color));

    session.load_snapshot(&before);
    assert_eq!(session.project().objects().len(), 1);
    assert_eq!(transforms(&session, 0), old_transforms);
}

#[test]
fn b_all_instances_split_highest_first_and_keep_zero_on_the_original() {
    let mut session = session_with_three_instances();
    let old_transforms = transforms(&session, 0);
    let before = session.snapshot();
    assert!(session.split_instances(0, &[0, 1, 2]).unwrap());
    assert_eq!(session.project().objects().len(), 3);
    assert_eq!(transforms(&session, 0), vec![old_transforms[0]]);
    assert_eq!(transforms(&session, 1), vec![old_transforms[2]]);
    assert_eq!(transforms(&session, 2), vec![old_transforms[1]]);
    session.load_snapshot(&before);
    assert!(
        !session
            .save_project(&ConfigOverrides::default())
            .unwrap()
            .is_empty()
    );
    assert_eq!(session.project().objects().len(), 1);
    assert_eq!(transforms(&session, 0), old_transforms);
}

#[test]
fn c_one_snapshot_restores_everything() {
    let mut session = session_with_three_instances();
    let before = session.snapshot();
    session.split_instances(0, &[1]).unwrap();
    session.split_instances(0, &[0, 1]).unwrap();
    assert_eq!(session.project().objects().len(), 3);
    session.load_snapshot(&before);
    assert_eq!(session.project().objects().len(), 1);
    assert_eq!(session.project().objects()[0].instances().len(), 3);
    assert!(session.project().objects()[0].is_painted(PaintChannel::Color));
    assert!(
        !session.project().objects()[0]
            .layer_config_ranges()
            .is_empty()
    );
}

#[test]
fn d_one_instance_object_is_refused_by_the_enable_rule() {
    let mut session = PlaterSession::load(SINGLE.to_vec()).unwrap();
    assert!(!session.can_set_instance_to_object(0));
    let before = session.snapshot();
    assert!(!session.split_instances(0, &[0]).unwrap());
    assert_eq!(session.project().objects().len(), 1);
    assert_eq!(session.project().objects()[0].instances().len(), 1);
    session.load_snapshot(&before);
}
