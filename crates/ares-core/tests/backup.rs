use std::collections::BTreeMap;

use ares_core::{
    BackupMember, ConfigOverrides, CoordinateType, PaintChannel, PaintTool, PlaterSession,
    PositionEdit,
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
    let mut restored = PlaterSession::load(TWO_OBJECTS.to_vec()).unwrap();
    restored
        .restore_backup(&second.manifest, &all, "two-plates.3mf")
        .unwrap();
    let actual = restored.save_project(&overrides).unwrap();
    assert_eq!(actual, expected);
}
