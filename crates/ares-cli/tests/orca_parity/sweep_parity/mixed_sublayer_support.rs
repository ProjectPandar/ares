//! GCode.cpp:8088-8122: emit mixed-slot support and support interface inside
//! the mixed sublayer loop with scaled height/flow after object islands.

use std::{
    fs,
    io::{Cursor, Read, Write},
};

use super::{compare_slice, temp_root};
use crate::runner::{OrcaRunner, repo_root};

fn patch_model_settings(data: Vec<u8>, object_id: &str, obj_pairs: &[(&str, &str)]) -> Vec<u8> {
    let mut xml = String::from_utf8(data).unwrap();
    let needle = format!("<object id=\"{object_id}\"");
    let start = xml.find(&needle).expect("object tag present");
    let close = start + xml[start..].find('>').expect("object tag closes") + 1;
    let mut inserted = String::new();
    for &(key, value) in obj_pairs {
        let existing = format!("<metadata key=\"{key}\" value=\"");
        if let Some(pos) = xml[close..].find(&existing) {
            let abs = close + pos + existing.len();
            let end = abs + xml[abs..].find('"').expect("attr closes");
            xml.replace_range(abs..end, value);
        } else {
            inserted.push_str(&format!("\n  <metadata key=\"{key}\" value=\"{value}\"/>"));
        }
    }
    xml.insert_str(close, &inserted);
    xml.into_bytes()
}

fn patch_project_settings(data: &[u8], proj_pairs: &[(&str, &str)]) -> Vec<u8> {
    let mut json: serde_json::Value = serde_json::from_slice(data).unwrap();
    let map = json.as_object_mut().unwrap();
    for &(key, value) in proj_pairs {
        map.insert(key.to_owned(), serde_json::Value::String(value.to_owned()));
    }
    serde_json::to_vec_pretty(&json).unwrap()
}

fn patch_project(
    base: &[u8],
    object_id: &str,
    obj_pairs: &[(&str, &str)],
    proj_pairs: &[(&str, &str)],
) -> Vec<u8> {
    let mut reader = zip::ZipArchive::new(Cursor::new(base)).unwrap();
    let mut out = Cursor::new(Vec::new());
    {
        let mut writer = zip::ZipWriter::new(&mut out);
        for index in 0..reader.len() {
            let mut file = reader.by_index(index).unwrap();
            let name = file.name().to_owned();
            let mut data = Vec::new();
            file.read_to_end(&mut data).unwrap();
            if name == "Metadata/model_settings.config" {
                data = patch_model_settings(data, object_id, obj_pairs);
            } else if name == "Metadata/project_settings.config" && !proj_pairs.is_empty() {
                data = patch_project_settings(&data, proj_pairs);
            }
            let options = zip::write::SimpleFileOptions::default()
                .compression_method(zip::CompressionMethod::Deflated);
            writer.start_file(name, options).unwrap();
            writer.write_all(&data).unwrap();
        }
        writer.finish().unwrap();
    }
    out.into_inner()
}

fn check_case(label: &str, obj_pairs: &[(&str, &str)], proj_pairs: &[(&str, &str)]) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = temp_root(&format!("mixed-sublayer-support-{label}-"));
    let base = fs::read(
        repo_root().join("tests/parity/mixed-overhang-reference-flow/volumetric-cap-lifted.3mf"),
    )
    .unwrap();
    let project = patch_project(&base, "2", obj_pairs, proj_pairs);
    let input = root.join("input.3mf");
    fs::write(&input, project).unwrap();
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
fn mixed_sublayer_tree_support_interface_matches_native() {
    check_case(
        "tree-interface",
        &[
            ("enable_support", "1"),
            ("support_type", "tree(auto)"),
            ("support_interface_filament", "3"),
        ],
        &[],
    );
}

#[test]
fn mixed_sublayer_normal_support_and_interface_matches_native() {
    check_case(
        "normal-both",
        &[
            ("enable_support", "1"),
            ("support_type", "normal(auto)"),
            ("support_filament", "3"),
            ("support_interface_filament", "3"),
        ],
        &[],
    );
}

#[test]
fn mixed_sublayer_tree_support_with_prime_tower_matches_native() {
    check_case(
        "tree-tower",
        &[
            ("enable_support", "1"),
            ("support_type", "tree(auto)"),
            ("support_filament", "1"),
            ("support_interface_filament", "3"),
            ("extruder", "2"),
        ],
        &[("enable_prime_tower", "1")],
    );
}
