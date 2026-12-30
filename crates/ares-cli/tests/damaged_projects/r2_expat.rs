use std::io::Read;

use super::support::{Runner, compare, replace_members};

const SIMPLE: &[u8] = include_bytes!("../../../../tests/parity/export-stl-saved-project/saved.3mf");
const MODEL: &str = "3D/3dmodel.model";
const SETTINGS: &str = "Metadata/model_settings.config";
const ROOT_RELS: &str = "_rels/.rels";
const SUB_RELS: &str = "3D/_rels/3dmodel.model.rels";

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

fn utf16(text: &str, big_endian: bool, bom: bool) -> Vec<u8> {
    let mut out = if bom {
        if big_endian {
            vec![0xFE, 0xFF]
        } else {
            vec![0xFF, 0xFE]
        }
    } else {
        Vec::new()
    };
    for unit in text.encode_utf16() {
        if big_endian {
            out.extend_from_slice(&unit.to_be_bytes());
        } else {
            out.extend_from_slice(&unit.to_le_bytes());
        }
    }
    out
}

#[test]
fn expat_encoding_names_and_widths_match() {
    let Some(runner) = Runner::from_env("r2-encodings") else {
        return;
    };
    let settings = String::from_utf8(member(SIMPLE, SETTINGS)).unwrap();
    for (label, name) in [
        ("enc-latin1", "latin1"),
        ("enc-iso-8859-1-underscore", "iso_8859-1"),
        ("enc-ascii", "ascii"),
        ("enc-utf8", "utf8"),
    ] {
        let damaged = edit(SIMPLE, SETTINGS, |_| {
            settings.replacen("UTF-8", name, 1).into_bytes()
        });
        let (native, _) = compare(&runner, label, ("saved.3mf", &damaged), &["--info"], |_| {});
        assert_eq!(native.code, Some(250), "{label}");
    }
    for (label, name) in [
        ("enc-iso-8859-1", "iso-8859-1"),
        ("enc-us-ascii", "US-ASCII"),
        ("enc-utf-8", "utf-8"),
    ] {
        let damaged = edit(SIMPLE, SETTINGS, |_| {
            settings.replacen("UTF-8", name, 1).into_bytes()
        });
        let (native, _) = compare(&runner, label, ("saved.3mf", &damaged), &["--info"], |_| {});
        assert_eq!(native.code, Some(0), "{label}");
    }
    // Real ISO-8859-1 bytes in a declared ISO-8859-1 document.
    let latin1 = edit(SIMPLE, SETTINGS, |bytes| {
        let text = std::str::from_utf8(bytes)
            .unwrap()
            .replace("UTF-8", "ISO-8859-1");
        let (before, after) = text.split_once("cube10.stl").unwrap();
        let mut out = before.as_bytes().to_vec();
        out.extend_from_slice(b"caf\xE9.stl");
        out.extend_from_slice(after.as_bytes());
        out
    });
    let (native, _) = compare(
        &runner,
        "iso-8859-1-accent",
        ("saved.3mf", &latin1),
        &["--export-3mf", "out.3mf"],
        |_| {},
    );
    assert_eq!(native.code, Some(0));
    // Width mismatch: UTF-16 BOM with an 8-bit declaration.
    let utf16_mismatch = edit(SIMPLE, SETTINGS, |bytes| {
        utf16(std::str::from_utf8(bytes).unwrap(), false, true)
    });
    let (native, _) = compare(
        &runner,
        "utf16-bom-declared-utf8",
        ("saved.3mf", &utf16_mismatch),
        &["--info"],
        |_| {},
    );
    assert_eq!(native.code, Some(250));
    for (label, big_endian) in [("utf16le-no-bom", false), ("utf16be-no-bom", true)] {
        let no_bom = edit(SIMPLE, SETTINGS, |bytes| {
            let text = std::str::from_utf8(bytes).unwrap().replacen(
                "UTF-8",
                if big_endian { "UTF-16BE" } else { "UTF-16LE" },
                1,
            );
            utf16(&text, big_endian, false)
        });
        let (native, _) = compare(&runner, label, ("saved.3mf", &no_bom), &["--info"], |_| {});
        assert_eq!(native.code, Some(0), "{label}");
    }
}

// Expat 2.10.0, `xmltok.c` `checkXmlDeclVersionNum`: only `1.[0-9]+`.
fn declared_version(version: &str) -> Vec<u8> {
    text_edit(SIMPLE, MODEL, |text| {
        text.replacen("version=\"1.0\"", &format!("version=\"{version}\""), 1)
    })
}

#[test]
fn expat_declaration_prolog_and_epilog_match() {
    let Some(runner) = Runner::from_env("r2-declaration") else {
        return;
    };
    let model = String::from_utf8(member(SIMPLE, MODEL)).unwrap();
    let cases = [
        (
            "decl-order-swapped",
            text_edit(SIMPLE, MODEL, |text| {
                text.replacen(
                    "version=\"1.0\" encoding=\"UTF-8\"",
                    "encoding=\"UTF-8\" version=\"1.0\"",
                    1,
                )
            }),
            250,
        ),
        (
            "decl-standalone-bad",
            text_edit(SIMPLE, MODEL, |text| {
                text.replacen("?>", " standalone=\"maybe\"?>", 1)
            }),
            250,
        ),
        (
            "decl-standalone-yes",
            text_edit(SIMPLE, MODEL, |text| {
                text.replacen("?>", " standalone=\"yes\"?>", 1)
            }),
            0,
        ),
        ("decl-version-2", declared_version("2.0"), 250),
        ("decl-version-1-1", declared_version("1.1"), 0),
        ("decl-version-1-12", declared_version("1.12"), 0),
        ("decl-version-no-minor", declared_version("1."), 250),
        ("decl-version-suffix", declared_version("1.0a"), 250),
        ("decl-version-space", declared_version("1.0 "), 250),
        ("decl-version-empty", declared_version(""), 250),
        (
            "decl-after-whitespace",
            text_edit(SIMPLE, MODEL, |text| format!(" {text}")),
            250,
        ),
        (
            "epilog-junk",
            text_edit(SIMPLE, MODEL, |text| {
                text.replacen("</model>", "</model>junk", 1)
            }),
            250,
        ),
        (
            "epilog-second-root",
            text_edit(SIMPLE, MODEL, |text| {
                text.replacen("</model>", "</model><b/>", 1)
            }),
            250,
        ),
        (
            "epilog-comment-pi",
            text_edit(SIMPLE, MODEL, |text| {
                text.replacen("</model>", "</model><!-- ok --><?pi x?>", 1)
            }),
            0,
        ),
    ];
    for (label, damaged, code) in cases {
        let (native, _) = compare(&runner, label, ("saved.3mf", &damaged), &["--info"], |_| {});
        assert_eq!(native.code, Some(code), "{label}");
    }
    let _ = model;
}

#[test]
fn expat_doctype_entities_and_unknown_wrappers_match() {
    let Some(runner) = Runner::from_env("r2-doctype") else {
        return;
    };
    let text_entity = text_edit(SIMPLE, MODEL, |text| {
        let doctype = "<!DOCTYPE model [<!ENTITY e \"TitleText\">]>\n";
        text.replacen("<model ", &format!("{doctype}<model "), 1)
            .replacen(
                "<metadata name=\"Title\"></metadata>",
                "<metadata name=\"Title\">&e;</metadata>",
                1,
            )
    });
    let attr_entity = text_edit(SIMPLE, MODEL, |text| {
        let doctype = "<!DOCTYPE model [<!ENTITY e \"Title\">]>\n";
        text.replacen("<model ", &format!("{doctype}<model "), 1)
            .replacen(
                "<metadata name=\"Title\"></metadata>",
                "<metadata name=\"&e;\"></metadata>",
                1,
            )
    });
    let model_wrapper = text_edit(SIMPLE, MODEL, |text| {
        text.replacen(
            "<metadata name=\"Title\"></metadata>",
            "<foo><metadata name=\"Title\"></metadata></foo>",
            1,
        )
    });
    let settings_wrapper = text_edit(SIMPLE, SETTINGS, |text| {
        text.replacen(
            "<metadata key=\"name\" value=\"cube10.stl\"/>",
            "<foo><metadata key=\"name\" value=\"cube10.stl\"/></foo>",
            1,
        )
    });
    let rels_wrapper = text_edit(SIMPLE, ROOT_RELS, |text| {
        let start = text.find("<Relationship").unwrap();
        let end = text[start..].find("/>").unwrap() + start + 2;
        format!(
            "{}<foo>{}</foo>{}",
            &text[..start],
            &text[start..end],
            &text[end..]
        )
    });
    let sub_wrapper = text_edit(SIMPLE, SUB_RELS, |text| {
        let start = text.find("<Relationship").unwrap();
        let end = text[start..].find("/>").unwrap() + start + 2;
        format!(
            "{}<foo>{}</foo>{}",
            &text[..start],
            &text[start..end],
            &text[end..]
        )
    });
    for (label, damaged, expected) in [
        ("doctype-text-entity", text_entity, 0),
        ("doctype-attr-entity", attr_entity, 0),
        ("model-unknown-wrapper", model_wrapper, 0),
        ("settings-unknown-wrapper", settings_wrapper, 0),
        ("root-rels-wrapper", rels_wrapper, 250),
        ("sub-rels-wrapper", sub_wrapper, 0),
    ] {
        let (native, _) = compare(
            &runner,
            label,
            ("saved.3mf", &damaged),
            &["--export-3mf", "out.3mf"],
            |_| {},
        );
        assert_eq!(native.code, Some(expected), "{label}");
    }
}

#[test]
fn expat_accepts_many_attributes_and_deep_unknown_elements() {
    let Some(runner) = Runner::from_env("r2-limits") else {
        return;
    };
    let many_attrs = text_edit(SIMPLE, MODEL, |text| {
        let attrs = (0..1030)
            .map(|index| format!(" a{index}=\"1\""))
            .collect::<String>();
        text.replacen("<model ", &format!("<model{attrs} "), 1)
    });
    let deep = text_edit(SIMPLE, MODEL, |text| {
        let open = "<foo>".repeat(100_000);
        let close = "</foo>".repeat(100_000);
        text.replacen("</model>", &format!("{open}{close}</model>"), 1)
    });
    for (label, damaged) in [("many-attributes", many_attrs), ("deep-unknown", deep)] {
        let (native, _) = compare(&runner, label, ("saved.3mf", &damaged), &["--info"], |_| {});
        assert_eq!(native.code, Some(0), "{label}");
    }
}
