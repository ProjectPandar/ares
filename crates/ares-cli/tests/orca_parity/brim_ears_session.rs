//! Core Brim Ears session state and manual point edits.

use std::io::{Cursor, Read};

use ares_core::{ConfigOverrides, PlaterSession};

use crate::runner::repo_root;

const FIXTURE: &str = "tests/parity/planar-cut/clone-multivolume.3mf";

fn session() -> PlaterSession {
    let bytes = std::fs::read(repo_root().join(FIXTURE)).unwrap();
    PlaterSession::load(bytes).unwrap()
}

fn saved_member(project: &[u8], name: &str) -> Option<Vec<u8>> {
    let mut archive = zip::ZipArchive::new(Cursor::new(project)).unwrap();
    for index in 0..archive.len() {
        let mut file = archive.by_index(index).unwrap();
        if file.name() == name {
            let mut bytes = Vec::new();
            file.read_to_end(&mut bytes).unwrap();
            return Some(bytes);
        }
    }
    None
}

#[test]
fn brim_ears_manual_edits_persist_and_follow_upstream_rules() {
    let mut session = session();
    let view = session.open_brim_ears(0, 0).unwrap();
    assert!(view.entries.is_empty());
    assert!(view.selection_empty);
    assert!(view.detection_radius_max > 0.0);
    assert_eq!(view.max_angle, 125.0);
    assert_eq!(view.detection_radius, 1.0);
    assert!(!view.first_layer.is_empty());
    assert!(view.brim_not_painted);
    let default_radius = view.new_point_head_radius;
    assert!((0.1..=100.0).contains(&default_radius));

    // Left click adds at the object-space position with the current radius.
    assert!(session.brim_ears_add([0.0, 0.0, 1.0]).unwrap());
    let view = session.brim_ears_view().unwrap();
    assert_eq!(view.entries.len(), 1);
    assert_eq!(view.entries[0].point.head_front_radius, default_radius);
    assert!(view.entries[0].point.position[2] < 0.0);

    // Duplicate: exact f32 position and radius difference < 1e-4 is rejected.
    assert!(!session.brim_ears_add([0.0, 0.0, 1.0]).unwrap());
    session
        .brim_ears_set_new_radius(default_radius + 5e-5)
        .unwrap();
    assert!(!session.brim_ears_add([0.0, 0.0, 1.0]).unwrap());
    session
        .brim_ears_set_new_radius(default_radius + 2e-4)
        .unwrap();
    assert!(session.brim_ears_add([0.0, 0.0, 1.0]).unwrap());
    let view = session.brim_ears_view().unwrap();
    assert_eq!(view.entries.len(), 2);
    assert!(view.invalid_count <= view.entries.len());

    // Selecting one ear sets the new-point radius to its radius; clearing updates selection_empty.
    session.brim_ears_select(0).unwrap();
    let view = session.brim_ears_view().unwrap();
    assert!(view.entries[0].selected);
    assert!(!view.selection_empty);
    assert_eq!(
        view.new_point_head_radius,
        view.entries[0].point.head_front_radius
    );
    session.brim_ears_unselect(0).unwrap();
    assert!(session.brim_ears_view().unwrap().selection_empty);
    session.brim_ears_select_all().unwrap();
    let view = session.brim_ears_view().unwrap();
    assert!(view.entries.iter().all(|entry| entry.selected));
    assert_eq!(
        view.new_point_head_radius,
        view.entries[0].point.head_front_radius
    );

    // Radius change applies to selected entries; wheel steps by 0.1 clamped.
    session.brim_ears_set_selected_radius(12.5).unwrap();
    let view = session.brim_ears_view().unwrap();
    assert!(
        view.entries
            .iter()
            .all(|entry| entry.point.head_front_radius == 12.5)
    );
    assert_eq!(view.new_point_head_radius, 12.5);
    session.brim_ears_wheel_radius(true).unwrap();
    assert_eq!(
        session.brim_ears_view().unwrap().new_point_head_radius,
        12.6_f32
    );
    session.brim_ears_set_selected_radius(100.0).unwrap();
    session.brim_ears_wheel_radius(true).unwrap();
    assert_eq!(
        session.brim_ears_view().unwrap().new_point_head_radius,
        100.0
    );
    session.brim_ears_wheel_radius(false).unwrap();
    assert_eq!(
        session.brim_ears_view().unwrap().new_point_head_radius,
        99.9_f32
    );

    // Numeric radius changes only the new-point radius, not the selected ears.
    session.brim_ears_set_new_radius(7.0).unwrap();
    let view = session.brim_ears_view().unwrap();
    assert_eq!(view.new_point_head_radius, 7.0);
    assert!(
        view.entries
            .iter()
            .all(|entry| entry.point.head_front_radius == 99.9_f32)
    );

    // Drag changes only x/y and keeps z; write happens only when the drag ends.
    let before = view.entries[0].point;
    session.brim_ears_drag_start(Some(0)).unwrap();
    session.brim_ears_drag_to([3.0, 4.0, 50.0]).unwrap();
    assert!(session.brim_ears_drag_moved());
    let dragged = session.brim_ears_view().unwrap().entries[0].point;
    assert_eq!(dragged.position[0], 3.0);
    assert_eq!(dragged.position[1], 4.0);
    assert_eq!(dragged.position[2], before.position[2]);
    assert_eq!(session.project().objects()[0].brim_points()[0], before);
    assert!(session.brim_ears_drag_end().unwrap());
    // A drag writes the model on the next update_model_object, not on release.
    assert_eq!(session.project().objects()[0].brim_points()[0], before);

    // Delete selected and delete all; model stays synchronized.
    session.brim_ears_clear_selection().unwrap();
    session.brim_ears_select(0).unwrap();
    session.brim_ears_delete_selected().unwrap();
    assert_eq!(session.project().objects()[0].brim_points().len(), 1);
    assert!(session.brim_ears_delete_all().unwrap());
    assert!(session.project().objects()[0].brim_points().is_empty());
    assert!(!session.brim_ears_delete_all().unwrap());

    // Adding again then closing persists the model and the saved 3MF member.
    session.brim_ears_add([1.0, 2.0, 1.0]).unwrap();
    let saved = session.save_project(&ConfigOverrides::default()).unwrap();
    assert!(saved_member(&saved, "Metadata/brim_ear_points.txt").is_some());
    session.close_brim_ears().unwrap();
    assert_eq!(session.project().objects()[0].brim_points().len(), 1);
    assert!(session.brim_ears_view().is_none());

    // Reopening reloads the points and persists the tool preferences.
    let view = session.open_brim_ears(0, 0).unwrap();
    assert_eq!(view.entries.len(), 1);
    assert_eq!(view.new_point_head_radius, 99.9_f32);

    // The warning link sets the object's brim_type to painted without a model option snapshot API.
    session.brim_ears_set_brim_type_painted().unwrap();
    let view = session.brim_ears_view().unwrap();
    assert!(!view.brim_not_painted);
    assert_eq!(
        session.project().objects()[0].object_overrides().brim_type,
        Some(ares_core::ProcessBrimType::Painted)
    );
}

#[test]
fn brim_ears_auto_generate_adds_ears_without_deleting_existing_points() {
    let mut session = session();
    let view = session.open_brim_ears(0, 0).unwrap();
    let areas = view.first_layer.len();
    assert!(areas > 0);
    let radius = view.new_point_head_radius;
    assert!(session.brim_ears_add([0.0, 0.0, 1.0]).unwrap());
    let manual = session.brim_ears_view().unwrap().entries[0].point;
    session.brim_ears_set_max_angle(150.0).unwrap();
    session.brim_ears_set_detection_radius(0.5).unwrap();
    session.brim_ears_set_new_radius(2.0).unwrap();
    let mut added = false;
    for area in 0..areas {
        added |= session.brim_ears_auto_generate_area(area).unwrap();
    }
    session.brim_ears_auto_generate_finish().unwrap();
    assert!(added);
    let view = session.brim_ears_view().unwrap();
    assert_eq!(view.entries[0].point, manual);
    assert!(
        view.entries[1..]
            .iter()
            .all(|entry| entry.point.head_front_radius == 2.0)
    );
    assert_eq!(
        session.project().objects()[0].brim_points().len(),
        view.entries.len()
    );

    // Repeating the same generation rejects duplicates and preserves the cache.
    let count = view.entries.len();
    for area in 0..areas {
        assert!(!session.brim_ears_auto_generate_area(area).unwrap());
    }
    session.brim_ears_auto_generate_finish().unwrap();
    let view = session.brim_ears_view().unwrap();
    assert_eq!(view.entries.len(), count);
    assert_eq!(view.new_point_head_radius, 2.0);
    assert_eq!(view.max_angle, 150.0);
    assert_eq!(view.detection_radius, 0.5);
    assert_ne!(radius, 2.0);
}
