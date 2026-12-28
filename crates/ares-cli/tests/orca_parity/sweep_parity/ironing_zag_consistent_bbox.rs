//! Fill.cpp:1792,1805 + FillRectilinear.cpp:2788-2793: ZigZag, CrossZag, and
//! LockedZag ironing use `has_consistent_pattern()` with `object->bounding_box()`.

use std::{
    fs,
    io::{Cursor, Read, Write},
};

use super::{compare_slice, temp_root};
use crate::runner::{OrcaRunner, repo_root};

fn build_project(pattern: &str) -> Vec<u8> {
    let base =
        fs::read(repo_root().join("tests/parity/adaptive-cubic-bodies/x1c-stock.3mf")).unwrap();
    let mut reader = zip::ZipArchive::new(Cursor::new(base)).unwrap();
    let mut out = Cursor::new(Vec::new());
    {
        let mut writer = zip::ZipWriter::new(&mut out);
        for index in 0..reader.len() {
            let mut file = reader.by_index(index).unwrap();
            let name = file.name().to_owned();
            let mut data = Vec::new();
            file.read_to_end(&mut data).unwrap();
            let data = if name == "Metadata/project_settings.config" {
                let mut cfg: serde_json::Value = serde_json::from_slice(&data).unwrap();
                let obj = cfg.as_object_mut().unwrap();
                obj.insert("ironing_type".to_owned(), serde_json::json!("top"));
                obj.insert("ironing_pattern".to_owned(), serde_json::json!(pattern));
                obj.insert("ironing_spacing".to_owned(), serde_json::json!("0.2"));
                serde_json::to_vec_pretty(&cfg).unwrap()
            } else {
                data
            };
            let options = zip::write::SimpleFileOptions::default()
                .compression_method(zip::CompressionMethod::Deflated);
            writer.start_file(name, options).unwrap();
            writer.write_all(&data).unwrap();
        }
        writer.finish().unwrap();
    }
    out.into_inner()
}

fn check_case(pattern: &str) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = temp_root(&format!("ironing-zag-consistent-bbox-{pattern}-"));
    let input = root.join("input.3mf");
    fs::write(&input, build_project(pattern)).unwrap();
    let argv = [
        "--slice".into(),
        "0".into(),
        "--outputdir".into(),
        "out".into(),
        input.into_os_string(),
    ];
    compare_slice(&runner, &root, &argv);
}

#[test]
fn ironing_zigzag_consistent_bbox_matches_native() {
    check_case("zigzag");
}

#[test]
fn ironing_crosszag_consistent_bbox_matches_native() {
    check_case("crosszag");
}

#[test]
fn ironing_lockedzag_consistent_bbox_matches_native() {
    check_case("lockedzag");
}

#[test]
fn ironing_rectilinear_control_matches_native() {
    check_case("rectilinear");
}
