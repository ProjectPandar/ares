//! ToolOrdering.cpp:509,846-890 + GCode.cpp:4640-4663: sequential `ByObject`
//! tool ordering gates overridable entities and seeds objects in model order.

use std::{
    fs,
    io::{Cursor, Read, Write},
};

use super::{compare_slice, temp_root};
use crate::runner::{OrcaRunner, repo_root};

fn patch_entry(name: &str, data: Vec<u8>, flush_object_name: Option<&str>) -> Vec<u8> {
    if name == "Metadata/model_settings.config"
        && let Some(object_name) = flush_object_name
    {
        let xml = String::from_utf8(data).unwrap();
        let needle = format!("<metadata key=\"name\" value=\"{object_name}\"/>");
        let replacement =
            format!("{needle}\n    <metadata key=\"flush_into_objects\" value=\"1\"/>");
        assert!(xml.contains(&needle), "missing {needle}");
        return xml.replacen(&needle, &replacement, 1).into_bytes();
    }
    data
}

fn build_project(flush_object_name: Option<&str>) -> Vec<u8> {
    let base = fs::read(
        repo_root().join("tests/parity/by-object-first-layer-order/pool-flip-reverse.3mf"),
    )
    .unwrap();
    let mut reader = zip::ZipArchive::new(Cursor::new(base)).unwrap();
    let mut out = Cursor::new(Vec::new());
    {
        let mut writer = zip::ZipWriter::new(&mut out);
        for index in 0..reader.len() {
            let mut file = reader.by_index(index).unwrap();
            let name = file.name().to_owned();
            let mut data = Vec::new();
            file.read_to_end(&mut data).unwrap();
            let data = patch_entry(&name, data, flush_object_name);
            let options = zip::write::SimpleFileOptions::default()
                .compression_method(zip::CompressionMethod::Deflated);
            writer.start_file(name, options).unwrap();
            writer.write_all(&data).unwrap();
        }
        writer.finish().unwrap();
    }
    out.into_inner()
}

fn check_case(label: &str, flush_object_name: Option<&str>) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = temp_root(&format!("by-object-flush-model-order-{label}-"));
    let input = root.join("input.3mf");
    fs::write(&input, build_project(flush_object_name)).unwrap();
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
fn by_object_flush_obj3_matches_native() {
    check_case("flush-obj3", Some("Object 1"));
}

#[test]
fn by_object_flush_obj5_matches_native() {
    check_case("flush-obj5", Some("Object 2"));
}

#[test]
fn by_object_no_flush_control_matches_native() {
    check_case("control", None);
}
