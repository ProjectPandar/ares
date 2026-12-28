use std::io::Read;

use super::support::{Runner, compare, replace_members};

const RANGES: &[u8] =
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
        change(std::str::from_utf8(bytes).unwrap()).into_bytes()
    })
}

#[test]
fn property_tree_declarations_bom_and_encodings_match_rapidxml() {
    let Some(runner) = Runner::from_env("r1-declarations") else {
        return;
    };
    let ranges_name = "Metadata/layer_config_ranges.xml";
    let text = String::from_utf8(member(RANGES, ranges_name)).unwrap();
    for (label, encoding) in [
        ("encoding-windows-1252", "windows-1252"),
        ("encoding-bogus", "bogus"),
        ("encoding-utf-16-8bit", "utf-16"),
    ] {
        let damaged = edit(RANGES, ranges_name, |_| {
            text.replacen("UTF-8", encoding, 1).into_bytes()
        });
        let (native, _) = compare(&runner, label, ("saved.3mf", &damaged), &["--info"], |_| {});
        assert_eq!(native.code, Some(0), "{label}");
    }
    let bom = edit(RANGES, ranges_name, |bytes| {
        let mut out = vec![0xEF, 0xBB, 0xBF];
        out.extend_from_slice(bytes);
        out
    });
    let utf16_bom = edit(RANGES, ranges_name, |_| {
        let mut out = vec![0xFF, 0xFE];
        for unit in text.encode_utf16() {
            out.extend_from_slice(&unit.to_le_bytes());
        }
        out
    });
    let utf16_no_bom = edit(RANGES, ranges_name, |_| {
        let mut out = Vec::new();
        for unit in text.encode_utf16() {
            out.extend_from_slice(&unit.to_le_bytes());
        }
        out
    });
    for (label, input, code) in [
        ("bom-utf8", bom, 0),
        ("utf16-bom", utf16_bom, 250),
        ("utf16-no-bom", utf16_no_bom, 250),
    ] {
        let (native, _) = compare(&runner, label, ("saved.3mf", &input), &["--info"], |_| {});
        assert_eq!(native.code, Some(code), "{label}");
    }
}

#[test]
fn property_tree_accepts_rapidxml_quirks() {
    let Some(runner) = Runner::from_env("r1-quirks") else {
        return;
    };
    let ranges_name = "Metadata/layer_config_ranges.xml";
    let custom_name = "Metadata/custom_gcode_per_layer.xml";
    let cases = [
        (
            "after-root-element",
            edit(RANGES, ranges_name, |bytes| {
                [bytes, b"<b/>".as_slice()].concat()
            }),
        ),
        (
            "nul-ends-document",
            edit(RANGES, ranges_name, |bytes| {
                [bytes, b"\0<broken".as_slice()].concat()
            }),
        ),
        (
            "comment-double-hyphen",
            text_edit(RANGES, ranges_name, |text| {
                text.replacen("<objects>", "<!-- a -- b --><objects>", 1)
            }),
        ),
        (
            "doctype-before-root",
            text_edit(RANGES, ranges_name, |text| {
                let pos = text.find("<objects>").unwrap();
                format!(
                    "{}<!DOCTYPE objects [<!ENTITY e \"1\">]>{}",
                    &text[..pos],
                    &text[pos..]
                )
            }),
        ),
        (
            "duplicate-attributes",
            text_edit(RANGES, ranges_name, |text| {
                text.replacen("min_z=\"0.3\"", "min_z=\"0.3\" min_z=\"0.4\"", 1)
            }),
        ),
        (
            "lone-ampersand",
            text_edit(CUSTOM, custom_name, |text| {
                text.replacen("extra=\"G4 S1\"", "extra=\"a & b\"", 1)
            }),
        ),
        (
            "unknown-entity",
            text_edit(CUSTOM, custom_name, |text| {
                text.replacen("extra=\"G4 S1\"", "extra=\"&foo;\"", 1)
            }),
        ),
        (
            "char-ref-zero",
            text_edit(CUSTOM, custom_name, |text| {
                text.replacen("extra=\"G4 S1\"", "extra=\"a&#0;b\"", 1)
            }),
        ),
        (
            "char-ref-control",
            text_edit(CUSTOM, custom_name, |text| {
                text.replacen("extra=\"G4 S1\"", "extra=\"a&#1;b&#xFFFF;\"", 1)
            }),
        ),
        (
            "less-than-in-attribute",
            text_edit(CUSTOM, custom_name, |text| {
                text.replacen("extra=\"G4 S1\"", "extra=\"a < b\"", 1)
            }),
        ),
        (
            "control-in-attribute",
            text_edit(CUSTOM, custom_name, |text| {
                text.replacen("extra=\"G4 S1\"", "extra=\"a\x01b\"", 1)
            }),
        ),
        (
            "many-attributes",
            text_edit(RANGES, ranges_name, |text| {
                let attrs = (0..1030)
                    .map(|index| format!(" a{index}=\"1\""))
                    .collect::<String>();
                text.replacen("<objects>", &format!("<objects{attrs}>"), 1)
            }),
        ),
    ];
    for (label, input) in cases {
        let (native, _) = compare(&runner, label, ("saved.3mf", &input), &["--info"], |_| {});
        assert_eq!(native.code, Some(0), "{label}");
    }
}

#[test]
fn property_tree_parse_errors_and_missing_nodes_match_native() {
    let Some(runner) = Runner::from_env("r1-errors") else {
        return;
    };
    let ranges_name = "Metadata/layer_config_ranges.xml";
    let cut_name = "Metadata/cut_information.xml";
    let custom_name = "Metadata/custom_gcode_per_layer.xml";
    let cases = [
        (
            "ranges-truncate",
            edit(RANGES, ranges_name, |bytes| bytes[..70].to_vec()),
        ),
        (
            "cut-truncate",
            edit(CUT, cut_name, |bytes| bytes[..70].to_vec()),
        ),
        (
            "custom-truncate",
            edit(CUSTOM, custom_name, |bytes| bytes[..70].to_vec()),
        ),
        (
            "ranges-missing-min-z",
            text_edit(RANGES, ranges_name, |text| {
                text.replacen("min_z=\"0.3\" ", "", 1)
            }),
        ),
        (
            "ranges-no-objects",
            text_edit(RANGES, ranges_name, |text| {
                let start = text.find("<objects>").unwrap();
                let end = text.find("</objects>").unwrap() + "</objects>".len();
                format!("{}{}", &text[..start], &text[end..])
            }),
        ),
        (
            "cut-missing-id",
            text_edit(CUT, cut_name, |text| {
                text.replacen(" id=\"1\" check_sum", " check_sum", 1)
            }),
        ),
        (
            "custom-missing-color",
            text_edit(CUSTOM, custom_name, |text| {
                text.replacen(" color=\"#FF0000\"", "", 1)
            }),
        ),
    ];
    for (label, input) in cases {
        let (native, _) = compare(&runner, label, ("saved.3mf", &input), &["--info"], |_| {});
        assert_eq!(native.code, Some(250), "{label}");
    }
}

#[test]
fn property_tree_exported_empty_range_is_self_closing() {
    let Some(runner) = Runner::from_env("r1-self-closing") else {
        return;
    };
    let damaged = text_edit(RANGES, "Metadata/layer_config_ranges.xml", |text| {
        text.replacen("<option opt_key=\"layer_height\">0.1</option>", "", 1)
    });
    let (native, _) = compare(
        &runner,
        "empty-range-export",
        ("saved.3mf", &damaged),
        &["--export-3mf", "out.3mf"],
        |_| {},
    );
    assert_eq!(native.code, Some(0));
}
