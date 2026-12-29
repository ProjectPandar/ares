use std::io::{Cursor, Read};

use ares_core::{ConfigOverrides, ObjectInfoSelection, PlaterSession};

const DAMAGED_OPEN: &[u8] = include_bytes!("../../../tests/parity/fix-model/damaged-open.3mf");
const DAMAGED_PAINTED: &[u8] =
    include_bytes!("../../../tests/parity/fix-model/damaged-painted.3mf");
const DAMAGED_FLOATING: &[u8] =
    include_bytes!("../../../tests/parity/fix-model/damaged-open-floating.3mf");
const NON_ROUND: &[u8] = include_bytes!("../../../tests/parity/fix-model-info/non-round.3mf");
const TWO_INSTANCES: &[u8] =
    include_bytes!("../../../tests/parity/planar-cut/clone-two-instance.3mf");

#[test]
fn damaged_open_repair_reports_message_and_clears_warning() {
    let mut session = PlaterSession::load(DAMAGED_OPEN.to_vec()).unwrap();
    let before = session.object_info(0, 0, None).unwrap();
    assert!(before.warning);
    assert!(before.text.starts_with("Object name: cube10.stl\n"));
    assert!(before.text.contains("non-manifold"));
    assert!(
        before
            .text
            .contains("Use \"Fix Model\" to repair the mesh.")
    );
    assert!(session.project().objects()[0].mesh_health().open_edges > 0);

    let report = session.fix_model_objects(&[0], false).unwrap();
    assert_eq!(report.repaired, vec!["cube10.stl"]);
    assert!(report.failed.is_empty());
    assert_eq!(report.unchanged, 0);
    assert_eq!(
        report.message(),
        "The following model object has been repaired:\n   - cube10.stl"
    );
    let after = session.object_info(0, 0, None).unwrap();
    assert!(!after.warning);
    assert_eq!(after.non_manifold_edges, 0);
    assert!(!after.text.contains("Tips:"));
    assert!(!after.text.contains("<Error>"));
    assert!(after.text.contains("Triangles: 12\n"));
    assert!(!session.project().objects()[0].mesh_health().warning());
}

#[test]
fn painting_preference_controls_repair_paint_removal() {
    let mut dropped = PlaterSession::load(DAMAGED_PAINTED.to_vec()).unwrap();
    let report = dropped.fix_model_objects(&[0], false).unwrap();
    assert!(report.painting_removed);
    assert_eq!(
        report.painting_notice(),
        Some("Custom supports and color painting were removed before repairing.")
    );
    let saved = dropped.save_project(&ConfigOverrides::default()).unwrap();
    assert_eq!(paint_attributes(&saved), 0);

    let mut kept = PlaterSession::load(DAMAGED_PAINTED.to_vec()).unwrap();
    let report = kept.fix_model_objects(&[0], true).unwrap();
    assert!(!report.painting_removed);
    assert_eq!(report.painting_notice(), None);
    let saved = kept.save_project(&ConfigOverrides::default()).unwrap();
    assert!(paint_attributes(&saved) > 0);
}

#[test]
fn floating_damaged_object_is_grounded_after_repair() {
    let mut session = PlaterSession::load(DAMAGED_FLOATING.to_vec()).unwrap();
    assert!((session.instance_transform(0, 0).unwrap().to_column_major()[14] - 12.0).abs() < 1e-9);
    let report = session.fix_model_objects(&[0], false).unwrap();
    assert_eq!(report.repaired, vec!["cube10.stl"]);
    assert!((session.instance_transform(0, 0).unwrap().to_column_major()[14] - 5.0).abs() < 1e-9);
}

fn paint_attributes(archive: &[u8]) -> usize {
    let mut zip = zip::ZipArchive::new(Cursor::new(archive)).unwrap();
    let mut count = 0;
    for index in 0..zip.len() {
        let mut member = zip.by_index(index).unwrap();
        let mut bytes = Vec::new();
        member.read_to_end(&mut bytes).unwrap();
        count += bytes
            .windows(b"paint_fuzzy_skin".len())
            .filter(|w| *w == b"paint_fuzzy_skin")
            .count();
    }
    count
}

#[test]
fn selection_info_formats_numbers_and_selection_counts_like_show_object_info() {
    let session = PlaterSession::load(NON_ROUND.to_vec()).unwrap();
    let text = session
        .selection_info(ObjectInfoSelection::Object { object: 0 })
        .unwrap()
        .text;
    assert!(text.starts_with("Object name: "));
    assert!(
        text.contains("Size: 12.345 x 12.345 x 12.345 mm\n"),
        "{text}"
    );
    assert!(text.contains("Volume: 1881.37 mm³\n"), "{text}");
    assert!(text.contains("Triangles: 12\n"), "{text}");
    assert!(!text.contains("<Error>"));

    assert_eq!(
        session
            .selection_info(ObjectInfoSelection::Closed)
            .unwrap()
            .text,
        ""
    );
    assert_eq!(
        session
            .selection_info(ObjectInfoSelection::MultipleObjects(2))
            .unwrap()
            .text,
        "Number of currently selected objects: 2\n"
    );
    assert_eq!(
        session
            .selection_info(ObjectInfoSelection::MultipleParts(3))
            .unwrap()
            .text,
        "Number of currently selected parts: 3\n"
    );

    let instances = PlaterSession::load(TWO_INSTANCES.to_vec()).unwrap();
    assert_eq!(
        instances
            .selection_info(ObjectInfoSelection::Object { object: 0 })
            .unwrap()
            .text,
        "",
        "whole multi-instance object shows no line"
    );
    let second = instances
        .selection_info(ObjectInfoSelection::Instance {
            object: 0,
            instance: 1,
        })
        .unwrap();
    assert!(
        second.text.contains("Size: 50 x 14 x 12 mm\n"),
        "{}",
        second.text
    );
    assert!(
        second.text.contains("Volume: 3504 mm³\n"),
        "{}",
        second.text
    );
}
