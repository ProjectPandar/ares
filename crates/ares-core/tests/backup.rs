use std::collections::BTreeMap;

use ares_core::{
    BackupMember, ConfigOverrides, CoordinateType, ObjectInfoSelection, PaintChannel, PaintTool,
    PartType, PlaterSession, PositionEdit, PrimitiveShape, backup_archive,
};

const TWO_OBJECTS: &[u8] =
    include_bytes!("../../../tests/parity/custom-gcode-overview/two-plates.3mf");

fn members(patches: &[ares_core::BackupPatch]) -> Vec<BackupMember> {
    let mut by_name = BTreeMap::new();
    for patch in patches {
        for member in &patch.written {
            by_name.insert(member.name.clone(), member.bytes.clone());
        }
    }
    by_name
        .into_iter()
        .map(|(name, bytes)| BackupMember { name, bytes })
        .collect()
}

#[test]
fn second_backup_after_painting_one_object_writes_only_that_member() {
    let mut session = PlaterSession::load(TWO_OBJECTS.to_vec()).unwrap();
    let first = session
        .backup_with_overrides(&ConfigOverrides::default())
        .unwrap();
    assert_eq!(first.written.len(), 2);
    assert!(first.removed.is_empty());
    assert!(!first.manifest.is_empty());
    assert!(
        first
            .written
            .iter()
            .any(|member| member.name.starts_with("3D/Objects/"))
    );

    let object = session.project().objects()[0].id();
    let volume = session.project().objects()[0].volumes()[0].id();
    session
        .begin_paint_tool(object, PaintChannel::Color)
        .unwrap();
    session
        .paint_facets(
            (object, volume),
            PaintChannel::Color,
            (0, [0.0, 0.0, 0.0]),
            (PaintTool::Triangle, 1),
        )
        .unwrap();
    session.release_paint(object, PaintChannel::Color).unwrap();

    let second = session
        .backup_with_overrides(&ConfigOverrides::default())
        .unwrap();
    assert_eq!(second.written.len(), 1);
    assert!(second.removed.is_empty());
    assert!(
        first
            .written
            .iter()
            .any(|member| member.name == second.written[0].name)
    );
    assert!(!second.manifest.is_empty());
}

#[test]
fn deleting_an_object_reports_its_member_removed() {
    let mut session = PlaterSession::load(TWO_OBJECTS.to_vec()).unwrap();
    let first = session
        .backup_with_overrides(&ConfigOverrides::default())
        .unwrap();
    session.delete_object(0).unwrap();
    let second = session
        .backup_with_overrides(&ConfigOverrides::default())
        .unwrap();
    assert_eq!(second.removed.len(), 1);
    assert!(
        first
            .written
            .iter()
            .any(|member| member.name == second.removed[0])
    );
    assert!(second.written.is_empty());
    assert!(!second.manifest.is_empty());
}

#[test]
fn restore_equals_the_edited_project_saved_normally() {
    let mut session = PlaterSession::load(TWO_OBJECTS.to_vec()).unwrap();
    let overrides = ConfigOverrides::from_json(br#"{"layer_height":"0.15"}"#).unwrap();
    let first = session.backup_with_overrides(&overrides).unwrap();

    let object = session.project().objects()[0].id();
    let volume = session.project().objects()[0].volumes()[0].id();
    session
        .begin_paint_tool(object, PaintChannel::Color)
        .unwrap();
    session
        .paint_facets(
            (object, volume),
            PaintChannel::Color,
            (0, [0.0, 0.0, 0.0]),
            (PaintTool::Triangle, 1),
        )
        .unwrap();
    session.release_paint(object, PaintChannel::Color).unwrap();
    session
        .set_instance_position(
            0,
            0,
            PositionEdit {
                axis: 0,
                value: 120.0,
            },
            CoordinateType::World,
        )
        .unwrap();
    let second = session.backup_with_overrides(&overrides).unwrap();
    let all = members(&[first, second.clone()]);

    let expected = session.save_project(&overrides).unwrap();
    let archive = backup_archive(&second.manifest, &all).unwrap();
    let restored = PlaterSession::load(archive).unwrap();
    let actual = restored.save_project(&overrides).unwrap();
    assert_eq!(actual, expected);
}

#[test]
fn deleting_the_first_object_still_restores_the_second_from_its_old_member() {
    let mut session = PlaterSession::load(TWO_OBJECTS.to_vec()).unwrap();
    let overrides = ConfigOverrides::default();
    let first = session.backup_with_overrides(&overrides).unwrap();
    session.delete_object(0).unwrap();
    let second = session.backup_with_overrides(&overrides).unwrap();
    assert_eq!(second.removed.len(), 1);
    let remaining: Vec<BackupMember> = members(&[first])
        .into_iter()
        .filter(|member| !second.removed.contains(&member.name))
        .collect();
    let expected = session.save_project(&overrides).unwrap();
    let archive = backup_archive(&second.manifest, &remaining).unwrap();
    let restored = PlaterSession::load(archive).unwrap();
    assert_eq!(restored.save_project(&overrides).unwrap(), expected);
}

#[test]
fn adding_a_part_then_restoring_equals_the_normal_save() {
    let mut session = PlaterSession::load(TWO_OBJECTS.to_vec()).unwrap();
    session.delete_object(1).unwrap();
    session
        .add_primitive(PrimitiveShape::Cube, &[10.0, 10.0, 10.0], false)
        .unwrap();
    let overrides = ConfigOverrides::default();
    let first = session.backup_with_overrides(&overrides).unwrap();
    session
        .add_part(
            (0, 0),
            PrimitiveShape::Cube,
            &[2.0, 2.0, 2.0],
            PartType::ModelPart,
        )
        .unwrap();
    let second = session.backup_with_overrides(&overrides).unwrap();
    assert_eq!(second.written.len(), 1);
    let all = members(&[first, second.clone()]);
    let expected = session.save_project(&overrides).unwrap();
    let archive = backup_archive(&second.manifest, &all).unwrap();
    let restored = PlaterSession::load(archive).unwrap();
    let reopened = PlaterSession::load(expected).unwrap();
    assert_eq!(
        restored.save_project(&overrides).unwrap(),
        reopened.save_project(&overrides).unwrap()
    );
}

#[test]
fn copies_keep_complete_members_and_restore_after_deleting_the_first() {
    let mut session = PlaterSession::load(TWO_OBJECTS.to_vec()).unwrap();
    let overrides = ConfigOverrides::default();
    let first = session.backup_with_overrides(&overrides).unwrap();
    assert_eq!(first.written.len(), 2);
    for member in &first.written {
        let text = String::from_utf8_lossy(&member.bytes);
        assert!(text.contains("<mesh>"));
        assert!(text.contains("<vertex "));
    }
    let before = session
        .selection_info(
            &[ObjectInfoSelection {
                object: 1,
                instance: Some(0),
                volume: None,
            }],
            false,
        )
        .unwrap()
        .text;
    let position = session.instance_transform(1, 0).unwrap();
    session.delete_object(0).unwrap();
    let second = session.backup_with_overrides(&overrides).unwrap();
    assert_eq!(second.removed.len(), 1);
    let remaining: Vec<BackupMember> = members(&[first])
        .into_iter()
        .filter(|member| !second.removed.contains(&member.name))
        .collect();
    let archive = backup_archive(&second.manifest, &remaining).unwrap();
    let restored = PlaterSession::load(archive).unwrap();
    let after = restored
        .selection_info(
            &[ObjectInfoSelection {
                object: 0,
                instance: Some(0),
                volume: None,
            }],
            false,
        )
        .unwrap()
        .text;
    assert_eq!(after, before);
    assert_eq!(restored.instance_transform(0, 0).unwrap(), position);
}

#[test]
fn moving_or_renaming_a_part_does_not_rewrite_its_member() {
    let mut session = PlaterSession::load(TWO_OBJECTS.to_vec()).unwrap();
    let overrides = ConfigOverrides::default();
    session.backup_with_overrides(&overrides).unwrap();
    session
        .set_instance_position(
            0,
            0,
            PositionEdit {
                axis: 0,
                value: 120.0,
            },
            CoordinateType::World,
        )
        .unwrap();
    session.rename_part(0, 0, "renamed-part").unwrap();
    let second = session.backup_with_overrides(&overrides).unwrap();
    assert!(second.written.is_empty());
    assert!(second.removed.is_empty());
}

#[test]
fn renaming_an_object_writes_the_new_path_and_removes_the_old_one() {
    let mut session = PlaterSession::load(TWO_OBJECTS.to_vec()).unwrap();
    let overrides = ConfigOverrides::default();
    let first = session.backup_with_overrides(&overrides).unwrap();
    session.rename_object(0, "renamed-object").unwrap();
    let second = session.backup_with_overrides(&overrides).unwrap();
    assert_eq!(second.written.len(), 1);
    assert_eq!(second.removed.len(), 1);
    assert!(second.written[0].name.contains("renamed-object"));
    assert!(
        first
            .written
            .iter()
            .any(|member| member.name == second.removed[0])
    );
}

#[test]
fn forgetting_the_backup_state_writes_every_member_again() {
    let mut session = PlaterSession::load(TWO_OBJECTS.to_vec()).unwrap();
    let overrides = ConfigOverrides::default();
    session.backup_with_overrides(&overrides).unwrap();
    session.forget_backup();
    let second = session.backup_with_overrides(&overrides).unwrap();
    assert_eq!(second.written.len(), 2);
}
