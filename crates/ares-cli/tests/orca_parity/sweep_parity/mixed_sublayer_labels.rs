//! GCode.cpp:8123-8129: flush pending exclude-object end labels at the end of
//! every tool pass on layers with mixed_sub_layer_groups.

use std::{
    fs,
    io::{Cursor, Read, Write},
};

use super::{compare_slice, temp_root};
use crate::runner::{OrcaRunner, repo_root};

fn patch_model_settings(data: Vec<u8>, object_id: &str, pairs: &[(&str, &str)]) -> Vec<u8> {
    let mut xml = String::from_utf8(data).unwrap();
    let needle = format!("<object id=\"{object_id}\"");
    let start = xml.find(&needle).expect("object tag present");
    let pos = start + xml[start..].find('>').expect("object tag closes") + 1;
    let mut inserted = String::new();
    for (key, value) in pairs {
        inserted.push_str(&format!(
            "\n    <metadata key=\"{key}\" value=\"{value}\"/>"
        ));
    }
    xml.insert_str(pos, &inserted);
    xml.into_bytes()
}

fn patch_object_metadata(base: &[u8], object_id: &str, pairs: &[(&str, &str)]) -> Vec<u8> {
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
                data = patch_model_settings(data, object_id, pairs);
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

fn check_case(label: &str, pairs: &[(&str, &str)]) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = temp_root(&format!("mixed-sublayer-labels-{label}-"));
    let base = fs::read(
        repo_root().join("tests/parity/mixed-overhang-reference-flow/volumetric-cap-lifted.3mf"),
    )
    .unwrap();
    let project = patch_object_metadata(&base, "2", pairs);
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
fn mixed_sublayer_flushes_end_label_on_ordinary_support_tool_matches_native() {
    check_case("enable-support", &[("enable_support", "1")]);
}

#[test]
fn mixed_sublayer_flushes_end_label_with_bottom_interface_matches_native() {
    check_case(
        "bottom-interface",
        &[
            ("enable_support", "1"),
            ("support_on_build_plate_only", "0"),
            ("support_interface_bottom_layers", "2"),
            ("support_bottom_z_distance", "0"),
        ],
    );
}
