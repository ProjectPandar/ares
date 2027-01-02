//! Split to objects builds new objects (`ModelObject::split`, `Model.cpp:2233-2340`):
//! profile, ranges and the other new-object fields do not come from the source.

use std::io::{Cursor, Read, Write};

use ares_core::{ConfigOverrides, PlaterSession};
use zip::write::SimpleFileOptions;
use zip::{ZipArchive, ZipWriter};

const ONE_PART: &[u8] =
    include_bytes!("../../../tests/parity/split-painting/one-part-shells-painted.3mf");
const TWO_PARTS: &[u8] =
    include_bytes!("../../../tests/parity/split-painting/two-parts-painted.3mf");

fn with_profile_and_range(input: &[u8]) -> Vec<u8> {
    let mut source = ZipArchive::new(Cursor::new(input)).unwrap();
    let mut archive = ZipWriter::new(Cursor::new(Vec::new()));
    for index in 0..source.len() {
        let mut member = source.by_index(index).unwrap();
        let name = member.name().to_owned();
        let mut bytes = Vec::new();
        member.read_to_end(&mut bytes).unwrap();
        archive
            .start_file(name, SimpleFileOptions::default())
            .unwrap();
        archive.write_all(&bytes).unwrap();
    }
    archive
        .start_file(
            "Metadata/layer_heights_profile.txt",
            SimpleFileOptions::default(),
        )
        .unwrap();
    archive
        .write_all(b"object_id=1|0;0.3;0.3;0.2;0.6;0.1\n")
        .unwrap();
    archive
        .start_file(
            "Metadata/layer_config_ranges.xml",
            SimpleFileOptions::default(),
        )
        .unwrap();
    archive
        .write_all(
            b"<?xml version=\"1.0\" encoding=\"utf-8\"?>\n<objects><object id=\"1\"><range min_z=\"0.2\" max_z=\"0.4\"><option opt_key=\"layer_height\">0.1</option></range></object></objects>",
        )
        .unwrap();
    archive.finish().unwrap().into_inner()
}

fn has_member(archive: &[u8], name: &str) -> bool {
    ZipArchive::new(Cursor::new(archive))
        .unwrap()
        .file_names()
        .any(|candidate| candidate == name)
}

fn assert_new_objects(input: &[u8], results: usize) {
    let mut session = PlaterSession::load(with_profile_and_range(input)).unwrap();
    assert!(session.project().objects()[0].has_variable_layer_height());
    assert!(
        !session.project().objects()[0]
            .layer_config_ranges()
            .is_empty()
    );
    session.split_to_objects(0, false).unwrap();
    assert_eq!(session.project().objects().len(), results);
    for object in session.project().objects() {
        assert!(!object.has_variable_layer_height());
        assert!(object.layer_config_ranges().is_empty());
        assert!(object.module().is_empty());
    }
    let saved = session.save_project(&ConfigOverrides::default()).unwrap();
    assert!(!has_member(&saved, "Metadata/layer_heights_profile.txt"));
    assert!(!has_member(&saved, "Metadata/layer_config_ranges.xml"));
}

#[test]
fn single_part_split_to_objects_starts_without_profile_or_ranges() {
    assert_new_objects(ONE_PART, 2);
}

#[test]
fn multi_part_split_to_objects_starts_without_profile_or_ranges() {
    assert_new_objects(TWO_PARTS, 2);
}
