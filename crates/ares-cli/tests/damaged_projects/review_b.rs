use std::io::Read;

use super::support::{Runner, compare, replace_members};

const RANGES: &[u8] =
    include_bytes!("../../../../tests/parity/object-layer-profiles/layer-ranges.3mf");
const CUSTOM: &[u8] =
    include_bytes!("../../../../tests/parity/custom-gcode-overview/two-plates.3mf");
const RANGES_PATH: &str = "Metadata/layer_config_ranges.xml";
const CUSTOM_PATH: &str = "Metadata/custom_gcode_per_layer.xml";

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

fn text_edit(input: &[u8], name: &str, change: impl Fn(&str) -> String) -> Vec<u8> {
    let text = String::from_utf8(member(input, name)).unwrap();
    replace_members(input, &[(name, Some(change(&text).into_bytes()))])
}

fn option_value(text: &str, body: &str) -> String {
    text.replacen(">0.1<", &format!(">{body}<"), 1)
}

#[test]
fn property_tree_cdata_joins_node_data_like_rapidxml() {
    let Some(runner) = Runner::from_env("review-b-cdata") else {
        return;
    };
    for (label, body) in [
        ("cdata-whole", "<![CDATA[0.2]]>"),
        ("cdata-middle", "0.<![CDATA[2]]>"),
        ("cdata-tail", "<![CDATA[0.]]>2"),
        ("cdata-two", "<![CDATA[0.]]><![CDATA[2]]>"),
        ("cdata-after-space", " <![CDATA[0.2]]>"),
    ] {
        let input = text_edit(RANGES, RANGES_PATH, |text| option_value(text, body));
        let (native, _) = compare(
            &runner,
            label,
            ("saved.3mf", &input),
            &["--slice", "1", "--outputdir", "out"],
            |_| {},
        );
        assert_eq!(native.code, Some(0), "{label}");
    }
}

#[test]
fn property_tree_numeric_references_and_option_errors_match() {
    let Some(runner) = Runner::from_env("review-b-entities") else {
        return;
    };
    let ref4c = text_edit(RANGES, RANGES_PATH, |text| option_value(text, "0.&#4C;"));
    let (native, _) = compare(
        &runner,
        "decimal-hex-digits",
        ("saved.3mf", &ref4c),
        &["--slice", "1", "--outputdir", "out"],
        |_| {},
    );
    assert_eq!(native.code, Some(0));
    for (label, input) in [
        (
            "option-overflow",
            text_edit(RANGES, RANGES_PATH, |text| {
                option_value(text, "&#4294967352;")
            }),
        ),
        (
            "min-z-overflow",
            text_edit(RANGES, RANGES_PATH, |text| {
                text.replacen("min_z=\"0.3\"", "min_z=\"&#4294967352;\"", 1)
            }),
        ),
        (
            "top-z-overflow",
            text_edit(CUSTOM, CUSTOM_PATH, |text| {
                text.replacen(
                    "top_z=\"0.40000000596046448\"",
                    "top_z=\"&#4294967352;\"",
                    1,
                )
            }),
        ),
        (
            "option-no-semicolon",
            text_edit(RANGES, RANGES_PATH, |text| {
                option_value(text, "&#99999999999")
            }),
        ),
        (
            "option-bad-value",
            text_edit(RANGES, RANGES_PATH, |text| option_value(text, "&amp;#50;")),
        ),
    ] {
        let (native, _) = compare(&runner, label, ("saved.3mf", &input), &["--info"], |_| {});
        assert_eq!(native.code, Some(250), "{label}");
    }
}
