use std::io::Read;

use super::support::{Runner, compare, replace_members};

const LAYER_RANGES: &[u8] =
    include_bytes!("../../../../tests/parity/object-layer-profiles/layer-ranges.3mf");
const CUT: &[u8] =
    include_bytes!("../../../../tests/parity/export-stl-saved-project/saved-cut.3mf");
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
        let text = String::from_utf8(bytes.to_vec()).unwrap();
        change(&text).into_bytes()
    })
}

#[test]
fn cut_information_signed_size_t_and_ranges_stream_rules_match_native() {
    let Some(runner) = Runner::from_env("s4-property-tree") else {
        return;
    };
    let cut_negative_id = text_edit(CUT, "Metadata/cut_information.xml", |text| {
        text.replacen("cut_id id=\"1\"", "cut_id id=\"-1\"", 1)
    });
    let cut_negative_count = text_edit(CUT, "Metadata/cut_information.xml", |text| {
        text.replacen("connectors_cnt=\"0\"", "connectors_cnt=\"-1\"", 1)
    });
    let ranges_empty = edit(LAYER_RANGES, "Metadata/layer_config_ranges.xml", |_| {
        Vec::new()
    });
    let ranges_spaces = text_edit(LAYER_RANGES, "Metadata/layer_config_ranges.xml", |text| {
        text.replacen("min_z=\"0.3\"", "min_z=\" 0.3 \"", 1)
    });
    let cg_spaces = text_edit(CUSTOM, "Metadata/custom_gcode_per_layer.xml", |text| {
        text.replacen(
            "top_z=\"0.40000000596046448\"",
            "top_z=\" 0.40000000596046448 \"",
            1,
        )
        .replacen("extruder=\"1\"", "extruder=\" 1 \"", 1)
    });
    for (label, input) in [
        ("cut-negative-id", cut_negative_id),
        ("cut-negative-connectors", cut_negative_count),
        ("ranges-empty", ranges_empty),
        ("ranges-spaces", ranges_spaces),
        ("custom-gcode-spaces", cg_spaces),
    ] {
        let (native, _) = compare(&runner, label, ("saved.3mf", &input), &["--info"], |_| {});
        assert_eq!(native.code, Some(0), "{label}");
    }
}
