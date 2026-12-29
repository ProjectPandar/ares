//! Fresh object and volume ids stay unique across cut, clone, copy/paste and assemble.

use std::collections::BTreeSet;

use std::io::{Cursor, Read, Write};

use ares_core::{Clipboard, PlaterSession, StlFile, StlImportOptions};

const ENDER3: &[u8] = include_bytes!("../../../tests/parity/orca_cli_ender3.3mf");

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
    session.cut((0, 0), 5.0, [true, true], false).unwrap();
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
    let files = [
        StlFile {
            name: "first.stl",
            bytes: cube,
        },
        StlFile {
            name: "second.stl",
            bytes: cube,
        },
    ];
    for (as_multipart, auto_drop) in [(true, true), (false, true), (false, false)] {
        let mut session = PlaterSession::load_stl_files(
            &files,
            StlImportOptions {
                as_multipart,
                auto_drop,
            },
        )
        .unwrap();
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
