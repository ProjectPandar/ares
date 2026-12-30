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
const MODIFIER: &[u8] =
    include_bytes!("../../../tests/parity/planar-cut/split-nonmodel-modifier.3mf");
const NEGATIVE: &[u8] =
    include_bytes!("../../../tests/parity/planar-cut/split-nonmodel-negative.3mf");
const ENFORCER: &[u8] =
    include_bytes!("../../../tests/parity/planar-cut/split-nonmodel-enforcer.3mf");
const BLOCKER: &[u8] =
    include_bytes!("../../../tests/parity/planar-cut/split-nonmodel-blocker.3mf");
const MULTI_INSTANCE_VOLUMES: &[u8] =
    include_bytes!("../../../tests/parity/fix-model-info/multi-instance-volumes.3mf");
const THREE_INSTANCE: &[u8] =
    include_bytes!("../../../tests/parity/fix-model-info/three-instance.3mf");
const TWO_OBJECTS: &[u8] =
    include_bytes!("../../../tests/parity/spiral-vase-witness/by-object-two-regions.3mf");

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
    assert!((session.instance_transform(0, 0).unwrap().to_column_major()[14] - 5.0).abs() < 1e-9);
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

fn item(object: usize, instance: Option<usize>, volume: Option<usize>) -> ObjectInfoSelection {
    ObjectInfoSelection {
        object,
        instance,
        volume,
    }
}

#[test]
fn selection_info_formats_numbers_and_selection_counts_like_show_object_info() {
    let session = PlaterSession::load(NON_ROUND.to_vec()).unwrap();
    let text = session
        .selection_info(&[item(0, None, None)], false)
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

    assert_eq!(session.selection_info(&[], false).unwrap().text, "");
    let instances = PlaterSession::load(TWO_INSTANCES.to_vec()).unwrap();
    assert_eq!(
        instances
            .selection_info(&[item(0, None, None)], false)
            .unwrap()
            .text,
        "",
        "whole multi-instance object shows no line"
    );
    let second = instances
        .selection_info(&[item(0, Some(1), None)], false)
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

#[test]
fn selection_info_derives_type_mode_and_counts_like_update_type() {
    for bytes in [MODIFIER, NEGATIVE, ENFORCER, BLOCKER] {
        let session = PlaterSession::load(bytes.to_vec()).unwrap();
        assert_eq!(
            session
                .selection_info(&[item(0, Some(0), Some(1))], false)
                .unwrap()
                .text,
            "",
            "non-model part selection shows no line"
        );
    }
    let session = PlaterSession::load(MODIFIER.to_vec()).unwrap();
    let part = session
        .selection_info(&[item(0, Some(0), Some(0))], false)
        .unwrap();
    assert!(
        part.text.starts_with("Part name: cut-prism.stl\n"),
        "{}",
        part.text
    );
    assert_eq!(
        part.repair,
        Some(ares_core::ObjectInfoRepair {
            object: 0,
            volume: Some(0)
        })
    );

    let multi = PlaterSession::load(MULTI_INSTANCE_VOLUMES.to_vec()).unwrap();
    assert_eq!(
        multi
            .selection_info(&[item(0, Some(0), None)], false)
            .unwrap()
            .text,
        "Number of currently selected objects: 1\n"
    );

    let three = PlaterSession::load(THREE_INSTANCE.to_vec()).unwrap();
    assert_eq!(
        three
            .selection_info(&[item(0, Some(0), None), item(0, Some(1), None)], false)
            .unwrap()
            .text,
        "Number of currently selected objects: 1\n"
    );
    assert_eq!(
        three
            .selection_info(
                &[
                    item(0, Some(0), None),
                    item(0, Some(1), None),
                    item(0, Some(2), None),
                ],
                false,
            )
            .unwrap()
            .text,
        ""
    );

    let loaded = PlaterSession::load(MODIFIER.to_vec()).unwrap();
    let object_line = loaded
        .selection_info(&[item(0, None, None)], false)
        .unwrap()
        .text;
    assert!(
        loaded
            .selection_info(
                &[item(0, Some(0), Some(0)), item(0, Some(0), Some(1))],
                false
            )
            .unwrap()
            .text
            == object_line,
        "all parts of one-instance object is the object line"
    );

    let objects = PlaterSession::load(TWO_OBJECTS.to_vec()).unwrap();
    assert_eq!(
        objects
            .selection_info(&[item(0, None, None), item(1, Some(0), Some(0))], false)
            .unwrap()
            .text,
        "Number of currently selected objects: 2\n"
    );
    assert_eq!(
        objects
            .selection_info(
                &[item(0, Some(0), Some(0)), item(1, Some(0), Some(0))],
                false
            )
            .unwrap()
            .text,
        "Number of currently selected parts: 2\n"
    );
}

#[test]
fn selection_info_formats_inches_like_show_object_info() {
    let session = PlaterSession::load(NON_ROUND.to_vec()).unwrap();
    let inches = session
        .selection_info(&[item(0, None, None)], true)
        .unwrap()
        .text;
    assert!(
        inches.contains("Size: 0.486024 x 0.486024 x 0.486024 in\n"),
        "{inches}"
    );
    assert!(inches.contains("Volume: 0.114808 in³\n"), "{inches}");
    assert!(!inches.contains(" mm"));
    let millimetres = session
        .selection_info(&[item(0, None, None)], false)
        .unwrap()
        .text;
    assert!(millimetres.contains("Size: 12.345 x 12.345 x 12.345 mm\n"));
}
