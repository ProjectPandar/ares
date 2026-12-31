//! Fresh object and volume ids stay unique across cut, clone, copy/paste and assemble.

use std::collections::BTreeSet;

use std::io::{Cursor, Read, Write};

use ares_core::{Clipboard, ConfigOverrides, PlaterSession};

const ENDER3: &[u8] = include_bytes!("../../../tests/parity/orca_cli_ender3.3mf");

fn stl_session(files: &[(&str, &[u8])], merge_files: bool, auto_drop: bool) -> PlaterSession {
    let catalog = r#"{"vendors":[{"id":"Acme","index":{"name":"Acme","machine_model_list":[{"name":"A1","sub_path":"model.json"}],"machine_list":[{"sub_path":"machine.json"}],"process_list":[{"sub_path":"process.json"}],"filament_list":[{"sub_path":"filament.json"}]},"files":{"model.json":{"name":"A1","nozzle_diameter":"0.4"},"machine.json":{"type":"machine","name":"A1","from":"system","instantiation":"true","printer_model":"A1","printer_variant":"0.4","nozzle_diameter":[0.4],"printable_area":["0x0","256x0","256x256","0x256"]},"process.json":{"type":"process","name":"Standard","from":"system","instantiation":"true","layer_height":"0.2"},"filament.json":{"type":"filament","name":"PLA","from":"system","instantiation":"true","filament_diameter":[1.75]}}}],"imports":[]}"#;
    let selection = r#"{"machine":"A1","process":"Standard","filaments":["PLA"]}"#;
    let overrides = ConfigOverrides::default();
    let request = ares_core::ProfileSliceRequest {
        filename: files[0].0,
        catalog_json: catalog,
        selection_json: selection,
        plate: Some(1),
        overrides: &overrides,
        placement: ares_core::Placement::Center,
    };
    let mut session = PlaterSession::load_empty_with_profiles(request).unwrap();
    let loaded = files
        .iter()
        .map(|(name, bytes)| {
            (
                ares_core::read_model_file(name, bytes).unwrap(),
                ares_core::ModelFileDecisions::default(),
            )
        })
        .collect();
    let prepared = session
        .prepare_geometry_files(loaded, merge_files, auto_drop)
        .unwrap();
    let answers = vec![false; prepared.questions().len()];
    session.add_geometry_files(prepared, answers).unwrap();
    session
}

fn assert_unique(session: &PlaterSession, step: &str) {
    let objects = session.project().objects();
    let object_ids: Vec<u32> = objects.iter().map(|object| object.id()).collect();
    let volume_ids: Vec<u32> = objects
        .iter()
        .flat_map(|object| object.volumes().iter().map(|volume| volume.id()))
        .collect();
    assert_eq!(
        object_ids.iter().copied().collect::<BTreeSet<_>>().len(),
        object_ids.len(),
        "duplicate object ids after {step}: {object_ids:?}"
    );
    assert_eq!(
        volume_ids.iter().copied().collect::<BTreeSet<_>>().len(),
        volume_ids.len(),
        "duplicate volume ids after {step}: {volume_ids:?}"
    );
}

#[test]
fn cut_clone_paste_and_assemble_keep_object_and_volume_ids_unique() {
    let mut session = PlaterSession::load(ENDER3.to_vec()).unwrap();
    assert_unique(&session, "load");
    session.cut((0, 0), 5.0, [true, true]).unwrap();
    assert_unique(&session, "cut");
    let mut clipboard = Clipboard::default();
    session
        .clone_objects(&[(0, 0)], 1, None, &mut clipboard)
        .unwrap();
    assert_unique(&session, "clone");
    session.copy_objects(&[(0, 0)], &mut clipboard).unwrap();
    session.paste_objects(&clipboard).unwrap();
    assert_unique(&session, "paste");
    session.assemble(&[0, 1], &[]).unwrap();
    assert_unique(&session, "assemble");
}

#[test]
fn split_paths_keep_object_and_volume_ids_unique() {
    let bytes = include_bytes!("../../../tests/parity/planar-cut/split-disconnected.3mf");
    let mut session = PlaterSession::load(bytes.to_vec()).unwrap();
    session.split_to_objects(0, false).unwrap();
    assert_unique(&session, "split_to_objects");

    let mut parts = PlaterSession::load(bytes.to_vec()).unwrap();
    parts.split_to_parts(0, 0).unwrap();
    assert_unique(&parts, "split_to_parts");
}

#[test]
fn stl_import_placement_keeps_object_and_volume_ids_unique() {
    let cube = include_bytes!("../../../tests/parity/cube10.stl");
    let files = [("first.stl", &cube[..]), ("second.stl", &cube[..])];
    for (as_multipart, auto_drop) in [(true, true), (false, true), (false, false)] {
        let mut session = stl_session(&files, as_multipart, auto_drop);
        assert_unique(&session, "stl import");
        let mut clipboard = Clipboard::default();
        session
            .clone_objects(&[(0, 0)], 1, None, &mut clipboard)
            .unwrap();
        assert_unique(&session, "stl import clone");
    }
}

#[test]
fn unversioned_multi_instance_import_keeps_ids_unique() {
    let source = include_bytes!("../../../tests/parity/planar-cut/clone-two-instance.3mf");
    let mut archive = zip::ZipArchive::new(Cursor::new(source)).unwrap();
    let mut writer = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for index in 0..archive.len() {
        let mut entry = archive.by_index(index).unwrap();
        if entry.name() != "3D/3dmodel.model" {
            writer.raw_copy_file(entry).unwrap();
            continue;
        }
        let mut model = String::new();
        entry.read_to_string(&mut model).unwrap();
        let model = model.replace(
            "<metadata name=\"BambuStudio:3mfVersion\">1</metadata>",
            "<metadata name=\"BambuStudio:3mfVersion\">0</metadata>",
        );
        writer
            .start_file(entry.name(), zip::write::SimpleFileOptions::default())
            .unwrap();
        writer.write_all(model.as_bytes()).unwrap();
    }
    let bytes = writer.finish().unwrap().into_inner();
    let session = PlaterSession::load(bytes).unwrap();
    assert_unique(&session, "unversioned multi-instance import");
}
