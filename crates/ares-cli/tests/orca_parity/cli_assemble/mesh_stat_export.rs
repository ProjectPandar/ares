//! Saved `mesh_stat` survives plain export and Save Project for an unchanged mesh; a simplified
//! mesh writes its zeroed current statistics (`bbs_3mf.cpp:8424-8432`).

use std::{
    collections::BTreeMap,
    fs,
    io::{Cursor, Read, Write},
    path::Path,
};

use ares_core::{ConfigOverrides, PlaterSession};
use quick_xml::{Reader, events::Event};
use zip::{ZipArchive, ZipWriter, write::SimpleFileOptions};

use super::route_harness::{parity_fixture, run_ares, run_native};
use crate::OrcaRunner;

const MODEL_SETTINGS: &str = "Metadata/model_settings.config";
const FIXTURE: &str = "summary/time-cost.3mf";

fn with_nonzero_mesh_stat() -> Vec<u8> {
    let source = fs::read(parity_fixture(FIXTURE)).unwrap();
    let mut archive = ZipArchive::new(Cursor::new(source)).unwrap();
    let mut writer = ZipWriter::new(Cursor::new(Vec::new()));
    for index in 0..archive.len() {
        let mut member = archive.by_index(index).unwrap();
        let name = member.name().to_owned();
        let mut data = Vec::new();
        member.read_to_end(&mut data).unwrap();
        if name == MODEL_SETTINGS {
            let xml = String::from_utf8(data).unwrap();
            let start = xml.find("<mesh_stat ").unwrap();
            let end = start + xml[start..].find("/>").unwrap() + 2;
            data = format!(
                "{}<mesh_stat edges_fixed=\"7\" degenerate_facets=\"3\" facets_removed=\"2\" facets_reversed=\"1\" backwards_edges=\"4\"/>{}",
                &xml[..start],
                &xml[end..]
            )
            .into_bytes();
        }
        writer
            .start_file(name, SimpleFileOptions::default())
            .unwrap();
        writer.write_all(&data).unwrap();
    }
    writer.finish().unwrap().into_inner()
}

fn mesh_stat(bytes: &[u8]) -> BTreeMap<String, String> {
    let mut archive = ZipArchive::new(Cursor::new(bytes)).unwrap();
    let mut xml = Vec::new();
    archive
        .by_name(MODEL_SETTINGS)
        .unwrap()
        .read_to_end(&mut xml)
        .unwrap();
    let mut reader = Reader::from_reader(xml.as_slice());
    loop {
        match reader.read_event().unwrap() {
            Event::Empty(start) if start.local_name().as_ref() == b"mesh_stat" => {
                return start
                    .attributes()
                    .map(|attribute| {
                        let attribute = attribute.unwrap();
                        (
                            String::from_utf8(attribute.key.as_ref().to_vec()).unwrap(),
                            String::from_utf8(attribute.value.as_ref().to_vec()).unwrap(),
                        )
                    })
                    .collect();
            }
            Event::Eof => panic!("no mesh_stat in exported model settings"),
            _ => {}
        }
    }
}

fn exported_mesh_stat(path: &Path) -> BTreeMap<String, String> {
    mesh_stat(&fs::read(path).unwrap())
}

#[test]
fn unchanged_nonzero_mesh_stat_matches_native_on_plain_export_and_save_project() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return crate::native_environment::skipped("mesh_stat export requires Native");
    };
    let input = with_nonzero_mesh_stat();
    let root = runner.work_dir().join("mesh-stat-export");
    let _ = fs::remove_dir_all(&root);
    let (native_dir, ares_dir) = (root.join("native"), root.join("ares"));
    for dir in [&native_dir, &ares_dir] {
        fs::create_dir_all(dir).unwrap();
        fs::write(dir.join("input.3mf"), &input).unwrap();
    }
    let args = ["--export-3mf", "out.3mf", "input.3mf"];
    let native = run_native(&runner, &native_dir, &args);
    assert_eq!(native.code, Some(0), "Native export: {}", native.stderr);
    let ares = run_ares(&ares_dir, None, &args);
    assert_eq!(ares.code, Some(0), "Ares export: {}", ares.stderr);
    let reference = exported_mesh_stat(&native_dir.join("out/out.3mf"));
    assert_eq!(
        reference,
        BTreeMap::from([
            ("edges_fixed".into(), "7".into()),
            ("degenerate_facets".into(), "3".into()),
            ("facets_removed".into(), "2".into()),
            ("facets_reversed".into(), "1".into()),
            ("backwards_edges".into(), "4".into()),
        ])
    );
    assert_eq!(
        exported_mesh_stat(&ares_dir.join("out/out.3mf")),
        reference,
        "plain export"
    );
    let session = PlaterSession::load(input).unwrap();
    let saved = session.save_project(&ConfigOverrides::default()).unwrap();
    assert_eq!(mesh_stat(&saved), reference, "Save Project");
}
