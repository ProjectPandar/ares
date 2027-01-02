//! Dragging object-list rows (`GUI_ObjectList.cpp:1938-2180`): references saved by the 2.5.5
//! window (`tests/parity/object-list-order/`).

use std::io::{Cursor, Read};

use ares_core::{ConfigOverrides, ObjectInfoSelection, PlaterSession};

use super::super::plater_archive::rewrite_archive;
use super::load;
use crate::runner::OrcaRunner;

const ROOT: &str = "tests/parity/object-list-order/";
fn overrides() -> ConfigOverrides {
    ConfigOverrides::default()
}

fn entry(bytes: &[u8], name: &str) -> String {
    let mut archive = zip::ZipArchive::new(Cursor::new(bytes)).unwrap();
    let mut text = String::new();
    archive
        .by_name(name)
        .unwrap()
        .read_to_string(&mut text)
        .unwrap();
    text
}

fn build_items(model: &str) -> Vec<String> {
    let mut items = Vec::new();
    let mut rest = model;
    while let Some(start) = rest.find("<item ") {
        let end = start + rest[start..].find("/>").unwrap();
        items.push(rest[start..end].to_string());
        rest = &rest[end + 2..];
    }
    items
}

fn tags(xml: &str, name: &str) -> Vec<String> {
    let open = format!("<{name}");
    let close = format!("</{name}>");
    let mut out = Vec::new();
    let mut rest = xml;
    while let Some(start) = rest.find(&open) {
        let end = rest[start..].find(&close).unwrap() + start + close.len();
        out.push(rest[start..end].to_string());
        rest = &rest[end..];
    }
    out
}

fn normalized(block: &str) -> String {
    block
        .lines()
        .filter(|line| {
            !line.contains("key=\"identify_id\"")
                && !line.contains("thumbnail")
                && !line.contains("top_file")
                && !line.contains("pick_file")
        })
        .collect::<Vec<_>>()
        .join("\n")
}

fn object_defs(settings: &str) -> Vec<String> {
    let mut defs: Vec<String> = tags(settings, "object")
        .iter()
        .map(|b| normalized(b))
        .collect();
    defs.sort();
    defs
}

fn plates(settings: &str) -> Vec<String> {
    tags(settings, "plate")
        .iter()
        .map(|b| normalized(b))
        .collect()
}

fn assemble(settings: &str) -> Vec<String> {
    let mut items: Vec<String> = settings
        .lines()
        .filter(|line| line.contains("<assemble_item"))
        .map(|line| line.trim().to_string())
        .collect();
    items.sort();
    items
}

fn files(bytes: &[u8]) -> Vec<String> {
    let mut archive = zip::ZipArchive::new(Cursor::new(bytes)).unwrap();
    let mut names: Vec<String> = (0..archive.len())
        .map(|i| archive.by_index(i).unwrap().name().to_string())
        .filter(|name| name.starts_with("3D/Objects/"))
        .collect();
    names.sort();
    names
}

fn assert_saved_like_window(label: &str, actual: &[u8], expected: &[u8]) {
    let model_actual = entry(actual, "3D/3dmodel.model");
    let model_expected = entry(expected, "3D/3dmodel.model");
    assert_eq!(
        build_items(&model_actual),
        build_items(&model_expected),
        "{label}: build items"
    );
    let settings_actual = entry(actual, "Metadata/model_settings.config");
    let settings_expected = entry(expected, "Metadata/model_settings.config");
    assert_eq!(
        object_defs(&settings_actual),
        object_defs(&settings_expected),
        "{label}: model_settings objects"
    );
    assert_eq!(
        plates(&settings_actual),
        plates(&settings_expected),
        "{label}: plate lists"
    );
    assert_eq!(
        assemble(&settings_actual),
        assemble(&settings_expected),
        "{label}: assemble"
    );
    assert_eq!(files(actual), files(expected), "{label}: mesh file names");
}

fn save(session: &PlaterSession) -> Vec<u8> {
    session.save_project(&overrides()).unwrap()
}

#[test]
fn move_object_saves_like_the_window() {
    let mut session = load(&format!("{ROOT}a-input.3mf"));
    assert!(session.can_move_object(0, 2));
    assert_eq!(
        session.move_object(0, 2).unwrap(),
        Some(ObjectInfoSelection {
            object: 2,
            instance: None,
            volume: None
        })
    );
    let expected = std::fs::read(super::repo_root().join(format!("{ROOT}a-2.5.5.3mf"))).unwrap();
    assert_saved_like_window("a", &save(&session), &expected);
}

#[test]
fn move_volume_over_modifier_saves_like_the_window() {
    let mut session = load(&format!("{ROOT}b-input.3mf"));
    assert!(session.can_move_volume(0, 2, 1));
    assert_eq!(
        session.move_volume(0, 2, 1).unwrap(),
        Some(ObjectInfoSelection {
            object: 0,
            instance: Some(0),
            volume: Some(1)
        })
    );
    let expected = std::fs::read(super::repo_root().join(format!("{ROOT}b-2.5.5.3mf"))).unwrap();
    assert_saved_like_window("b", &save(&session), &expected);
}

#[test]
fn move_model_part_first_saves_like_the_window() {
    let mut session = load(&format!("{ROOT}c-input.3mf"));
    assert!(session.can_move_volume(0, 1, 0));
    assert_eq!(
        session.move_volume(0, 1, 0).unwrap(),
        Some(ObjectInfoSelection {
            object: 0,
            instance: Some(0),
            volume: Some(0)
        })
    );
    let expected = std::fs::read(super::repo_root().join(format!("{ROOT}c-2.5.5.3mf"))).unwrap();
    assert_saved_like_window("c", &save(&session), &expected);
}

#[test]
fn refused_drops_leave_the_project_unchanged() {
    let mut session = load(&format!("{ROOT}d-input.3mf"));
    let before = save(&session);
    assert!(!session.can_move_object(1, 0));
    assert!(!session.can_move_volume(0, 1, 0));
    assert_eq!(session.move_object(1, 0).unwrap(), None);
    assert_eq!(session.move_volume(0, 1, 0).unwrap(), None);
    assert_eq!(save(&session), before);
}

#[test]
fn undo_and_redo_restore_the_order() {
    let mut session = load(&format!("{ROOT}a-input.3mf"));
    let before = save(&session);
    let snap_before = session.snapshot();
    session.move_object(0, 2).unwrap();
    let after = save(&session);
    let snap_after = session.snapshot();
    session.load_snapshot(&snap_before);
    assert_eq!(save(&session), before);
    session.load_snapshot(&snap_after);
    assert_eq!(save(&session), after);
}

#[test]
fn hidden_cut_connectors_keep_their_indices() {
    let mut session = load(&format!("{ROOT}connector-input.3mf"));
    let object = &session.project().objects()[0];
    assert!(object.is_cut());
    assert!(object.volumes()[0].is_cut_connector());
    assert_eq!(
        object
            .volumes()
            .iter()
            .map(|v| v.name())
            .collect::<Vec<_>>(),
        ["Base", "Modifier 1", "Modifier 2"]
    );
    // Visible rows 0 and 1 are model volumes 1 and 2; the hidden connector at 0 stays.
    assert!(session.can_move_volume(0, 1, 0));
    assert_eq!(
        session.move_volume(0, 1, 0).unwrap(),
        Some(ObjectInfoSelection {
            object: 0,
            instance: Some(0),
            volume: Some(1)
        })
    );
    let object = &session.project().objects()[0];
    assert!(object.volumes()[0].is_cut_connector());
    assert_eq!(
        object
            .volumes()
            .iter()
            .map(|v| v.name())
            .collect::<Vec<_>>(),
        ["Base", "Modifier 2", "Modifier 1"]
    );
}

fn by_object(bytes: Vec<u8>) -> Vec<u8> {
    rewrite_archive(&bytes, |name, text| {
        if name != "Metadata/project_settings.config" {
            return None;
        }
        let mut value: serde_json::Value = serde_json::from_str(text).unwrap();
        value["print_sequence"] = serde_json::json!("by object");
        Some(serde_json::to_string(&value).unwrap())
    })
}

#[test]
fn moved_projects_slice_like_the_native_command_line() {
    if OrcaRunner::from_env().unwrap().is_none() {
        return;
    }
    let mut a = load(&format!("{ROOT}a-input.3mf"));
    a.translate_instance(0, 0, [-15.0, 0.0, 0.0]).unwrap();
    a.translate_instance(1, 0, [5.0, 0.0, 0.0]).unwrap();
    a.translate_instance(2, 0, [25.0, 0.0, 0.0]).unwrap();
    a.move_object(0, 2).unwrap();
    let a_saved = by_object(save(&a));
    let mut a_reloaded = PlaterSession::load(a_saved.clone()).unwrap();
    super::assert_oracle_like_native("object-order-a-by-object", &mut a_reloaded, a_saved, 1);

    let mut b = load(&format!("{ROOT}b-input.3mf"));
    b.move_volume(0, 2, 1).unwrap();
    let b_saved = save(&b);
    let mut b_reloaded = PlaterSession::load(b_saved.clone()).unwrap();
    super::assert_oracle_like_native("object-order-b-modifiers", &mut b_reloaded, b_saved, 1);
}

// Format/STL.cpp:33-39 names the object after the file with its ending; bbs_3mf.cpp:7368 writes
// "3D/Objects/%s_%d.model" % obj->name % backup_id.
#[test]
fn new_objects_get_backup_numbers_before_a_move() {
    let cube = include_bytes!("../../../../tests/parity/cube10.stl");
    let stl_files = [
        ares_core::StlFile {
            name: "first.stl",
            bytes: cube,
        },
        ares_core::StlFile {
            name: "second.stl",
            bytes: cube,
        },
    ];
    let mut session = PlaterSession::load_stl_files(
        &stl_files,
        ares_core::StlImportOptions {
            as_multipart: false,
            auto_drop: true,
        },
    )
    .unwrap();
    session
        .add_primitive(ares_core::PrimitiveShape::Cube, &[10.0, 10.0, 10.0], false)
        .unwrap();
    assert!(session.move_object(2, 0).unwrap().is_some());
    let saved = save(&session);
    assert_eq!(
        files(&saved),
        [
            "3D/Objects/Cube_3.model",
            "3D/Objects/first.stl_1.model",
            "3D/Objects/second.stl_2.model"
        ]
    );
}

#[test]
fn foreign_project_numbers_objects_without_bambu_ids() {
    let mut session = load(&format!("{ROOT}foreign-input.3mf"));
    assert!(session.move_object(0, 0).unwrap().is_none());
    let saved = save(&session);
    assert_eq!(
        files(&saved),
        [
            "3D/Objects/A_1.model",
            "3D/Objects/B_2.model",
            "3D/Objects/C_3.model"
        ]
    );
}

fn object_uuids(model: &str) -> Vec<(String, String)> {
    let mut result = Vec::new();
    let mut rest = model;
    while let Some(start) = rest.find("<object id=\"") {
        rest = &rest[start + "<object id=\"".len()..];
        let (id, after) = rest.split_once('"').unwrap();
        let uuid_start = after.find("p:UUID=\"").unwrap() + "p:UUID=\"".len();
        let (uuid, tail) = after[uuid_start..].split_once('"').unwrap();
        result.push((id.to_owned(), uuid.to_owned()));
        rest = tail;
    }
    result.sort();
    result
}

fn triangles(session: &PlaterSession) -> Vec<usize> {
    session
        .project()
        .objects()
        .iter()
        .map(|object| {
            object
                .volumes()
                .iter()
                .map(|volume| volume.mesh().triangles().len())
                .sum()
        })
        .collect()
}

#[test]
fn duplicated_plate_saves_the_window_backup_ids_and_keeps_every_mesh() {
    let expected =
        std::fs::read(super::repo_root().join(format!("{ROOT}window-duplicate-plate.3mf")))
            .unwrap();
    let mut session = load("tests/parity/window-export/two-plates.3mf");
    session.duplicate_plate().unwrap();
    let actual = save(&session);
    assert_eq!(
        object_uuids(&entry(&actual, "3D/3dmodel.model")),
        object_uuids(&entry(&expected, "3D/3dmodel.model")),
        "object ids and UUIDs"
    );
    assert_eq!(files(&actual), files(&expected), "mesh member names");
    let reopened = PlaterSession::load(actual).unwrap();
    let expected_reopened = PlaterSession::load(expected).unwrap();
    let counts = triangles(&reopened);
    assert_eq!(counts, triangles(&expected_reopened), "reopened triangles");
    assert!(counts.iter().all(|&count| count > 0), "{counts:?}");
}
