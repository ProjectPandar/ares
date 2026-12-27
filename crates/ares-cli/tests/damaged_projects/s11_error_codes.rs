use std::io::Read;

use super::support::{Runner, compare, replace_members};

const SIMPLE: &[u8] = include_bytes!("../../../../tests/parity/export-stl-saved-project/saved.3mf");
const RANGES: &[u8] =
    include_bytes!("../../../../tests/parity/object-layer-profiles/layer-ranges.3mf");
const CUSTOM: &[u8] =
    include_bytes!("../../../../tests/parity/custom-gcode-overview/two-plates.3mf");

fn member(input: &[u8], name: &str) -> Vec<u8> {
    let mut archive = zip::ZipArchive::new(std::io::Cursor::new(input)).unwrap();
    let mut bytes = Vec::new();
    archive
        .by_name(name)
        .unwrap()
        .read_to_end(&mut bytes)
        .unwrap();
    bytes
}

fn edit(input: &[u8], name: &str, change: impl Fn(&[u8]) -> Vec<u8>) -> Vec<u8> {
    replace_members(input, &[(name, Some(change(&member(input, name))))])
}

fn text_edit(input: &[u8], name: &str, change: impl Fn(&str) -> String) -> Vec<u8> {
    edit(input, name, |bytes| {
        change(&String::from_utf8(bytes.to_vec()).unwrap()).into_bytes()
    })
}

#[test]
fn model_validation_errors_match_native_loading_failure() {
    let Some(runner) = Runner::from_env("s11-model-errors") else {
        return;
    };
    let archive = zip::ZipArchive::new(std::io::Cursor::new(SIMPLE)).unwrap();
    let object = archive
        .file_names()
        .find(|name| name.starts_with("3D/Objects/"))
        .unwrap()
        .to_owned();
    let missing_vertex = text_edit(SIMPLE, &object, |text| {
        let start = text.find("<vertex ").unwrap();
        let end = text[start..].find("/>").unwrap() + start + 2;
        format!("{}{}", &text[..start], &text[end..])
    });
    let missing_object = text_edit(SIMPLE, "3D/3dmodel.model", |text| {
        text.replacen("<object id=\"2\"", "<object id=\"99999\"", 1)
    });
    for (label, input) in [
        ("missing-vertex", missing_vertex),
        ("missing-object", missing_object),
    ] {
        let (native, _) = compare(&runner, label, ("saved.3mf", &input), &["--info"], |_| {});
        assert_eq!(native.code, Some(250), "{label}");
    }
}

#[test]
fn property_tree_reader_error_details_match_native() {
    let Some(runner) = Runner::from_env("s11-property-tree-errors") else {
        return;
    };
    let bad_id = text_edit(CUSTOM, "Metadata/custom_gcode_per_layer.xml", |text| {
        text.replacen("plate_info id=\"1\"", "plate_info id=\"abc\"", 1)
    });
    let bad_bound = text_edit(RANGES, "Metadata/layer_config_ranges.xml", |text| {
        text.replacen("min_z=\"0.3\"", "min_z=\"0,3\"", 1)
    });
    let no_objects = text_edit(RANGES, "Metadata/layer_config_ranges.xml", |text| {
        let start = text.find("<objects>").unwrap();
        let end = text.find("</objects>").unwrap() + "</objects>".len();
        format!("{}{}", &text[..start], &text[end..])
    });
    let duplicate_root = text_edit(RANGES, "Metadata/layer_config_ranges.xml", |text| {
        let start = text.find("<objects>").unwrap();
        let end = text.find("</objects>").unwrap() + "</objects>".len();
        format!("{}{}{}", &text[..end], &text[start..end], &text[end..])
    });
    for (label, input, args) in [
        ("custom-gcode-bad-id", bad_id, vec!["--info"]),
        ("ranges-bad-bound", bad_bound, vec!["--info"]),
        ("ranges-no-objects", no_objects, vec!["--info"]),
        (
            "ranges-duplicate-root-info",
            duplicate_root.clone(),
            vec!["--info"],
        ),
        (
            "ranges-duplicate-root-export",
            duplicate_root,
            vec!["--export-3mf", "out.3mf"],
        ),
    ] {
        let (native, _) = compare(&runner, label, ("saved.3mf", &input), &args, |_| {});
        if label.starts_with("ranges-duplicate") {
            assert_eq!(native.code, Some(0), "{label}");
        } else {
            assert_eq!(native.code, Some(250), "{label}");
        }
    }
}
