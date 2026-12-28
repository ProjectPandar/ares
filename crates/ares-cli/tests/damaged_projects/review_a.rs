use std::io::Read;

use super::support::{Runner, compare, replace_members};

const SIMPLE: &[u8] = include_bytes!("../../../../tests/parity/export-stl-saved-project/saved.3mf");
const MODEL: &str = "3D/3dmodel.model";
const SETTINGS: &str = "Metadata/model_settings.config";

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

fn object_name(value: &str) -> Vec<u8> {
    let marker = "<metadata key=\"name\" value=\"cube10.stl\"/>";
    text_edit(SIMPLE, SETTINGS, |text| {
        let (head, rest) = text.split_once(marker).unwrap();
        format!("{head}<metadata key=\"name\" value=\"{value}\"/>{rest}")
    })
}

fn part_name(value: &str) -> Vec<u8> {
    let marker = "<part id=\"1\" subtype=\"normal_part\">\n      <metadata key=\"name\" value=\"cube10.stl\"/>";
    text_edit(SIMPLE, SETTINGS, |text| {
        text.replacen(
            marker,
            &format!(
                "<part id=\"1\" subtype=\"normal_part\">\n      <metadata key=\"name\" value=\"{value}\"/>"
            ),
            1,
        )
    })
}

#[test]
fn expat_attribute_normalization_matches() {
    let Some(runner) = Runner::from_env("review-a-attributes") else {
        return;
    };
    for (label, raw) in [
        ("tab", "a\tb"),
        ("lf", "a\nb"),
        ("crlf", "a\r\nb"),
        ("cr", "a\rb"),
        ("crcr", "a\r\rb"),
    ] {
        for (kind, input) in [("object", object_name(raw)), ("part", part_name(raw))] {
            let case = format!("{kind}-name-{label}");
            let (native, _) = compare(
                &runner,
                &case,
                ("saved.3mf", &input),
                &["--export-3mf", "out.3mf"],
                |_| {},
            );
            assert_eq!(native.code, Some(0), "{case}");
        }
        if matches!(label, "tab" | "crlf") {
            let case = format!("slice-object-name-{label}");
            let (native, _) = compare(
                &runner,
                &case,
                ("saved.3mf", &object_name(raw)),
                &["--slice", "1", "--outputdir", "out"],
                |_| {},
            );
            assert_eq!(native.code, Some(0), "{case}");
        }
    }
    for (label, value) in [
        ("transform-crlf", "1 0 0 0\r\n1 0 0 0 1 110 110 5"),
        ("transform-tab", "1\t0 0 0 1 0 0 0 1 110 110 5"),
    ] {
        let input = text_edit(SIMPLE, MODEL, |text| {
            text.replacen(
                "transform=\"1 0 0 0 1 0 0 0 1 110 110 5\"",
                &format!("transform=\"{value}\""),
                1,
            )
        });
        let (native, _) = compare(
            &runner,
            label,
            ("saved.3mf", &input),
            &["--slice", "1", "--export-stl", "--outputdir", "out"],
            |_| {},
        );
        assert_eq!(native.code, Some(0), "{label}");
    }
    let entity_attr = text_edit(SIMPLE, SETTINGS, |text| {
        text.replacen(
            "<config>",
            "<!DOCTYPE config [<!ENTITY a \"na&#10;me\">]>\n<config>",
            1,
        )
        .replacen(
            "<metadata key=\"name\" value=\"cube10.stl\"/>",
            "<metadata key=\"name\" value=\"x&a;y\"/>",
            1,
        )
    });
    let (native, _) = compare(
        &runner,
        "entity-attribute-newline",
        ("saved.3mf", &entity_attr),
        &["--export-3mf", "out.3mf"],
        |_| {},
    );
    assert_eq!(native.code, Some(0));
}

#[test]
fn expat_text_rules_and_entity_limit_match() {
    let Some(runner) = Runner::from_env("review-a-text") else {
        return;
    };
    for tag in ["Title", "Description"] {
        for (label, value) in [("crlf", "a\r\nb"), ("cr", "a\rb"), ("ref13", "a&#13;b")] {
            let input = text_edit(SIMPLE, MODEL, |text| {
                text.replacen(
                    &format!("<metadata name=\"{tag}\"></metadata>"),
                    &format!("<metadata name=\"{tag}\">{value}</metadata>"),
                    1,
                )
            });
            let case = format!("{tag}-{label}");
            let (native, _) = compare(
                &runner,
                &case,
                ("saved.3mf", &input),
                &["--export-3mf", "out.3mf"],
                |_| {},
            );
            assert_eq!(native.code, Some(0), "{case}");
        }
        let blank = text_edit(SIMPLE, MODEL, |text| {
            text.replacen(
                &format!("<metadata name=\"{tag}\"></metadata>"),
                &format!("<metadata name=\"{tag}\">  </metadata>"),
                1,
            )
        });
        let case = format!("{tag}-blanks");
        let (native, _) = compare(
            &runner,
            &case,
            ("saved.3mf", &blank),
            &["--export-3mf", "out.3mf"],
            |_| {},
        );
        assert_eq!(native.code, Some(0), "{case}");
    }
    let cdata_end = text_edit(SIMPLE, MODEL, |text| {
        text.replacen(
            "<metadata name=\"Title\"></metadata>",
            "<metadata name=\"Title\">a]]>b</metadata>",
            1,
        )
    });
    let (native, _) = compare(
        &runner,
        "title-cdata-end",
        ("saved.3mf", &cdata_end),
        &["--info"],
        |_| {},
    );
    assert_eq!(native.code, Some(250));
    let a = "A".repeat(2000);
    let b = "&a;".repeat(100);
    let entities = format!("<!DOCTYPE model [<!ENTITY a \"{a}\"><!ENTITY b \"{b}\">]>");
    let bomb = text_edit(SIMPLE, MODEL, |text| {
        text.replacen("<model ", &format!("{entities}\n<model "), 1)
            .replacen(
                "<metadata name=\"Title\"></metadata>",
                "<metadata name=\"Title\">&b;&b;&b;&b;&b;&b;&b;&b;&b;&b;</metadata>",
                1,
            )
    });
    let (native, _) = compare(
        &runner,
        "title-entity-2mb",
        ("saved.3mf", &bomb),
        &["--info"],
        |_| {},
    );
    assert_eq!(native.code, Some(0));
}
