use std::io::Read;

use super::support::{Runner, compare, replace_members};

const SIMPLE: &[u8] = include_bytes!("../../../../tests/parity/export-stl-saved-project/saved.3mf");
const CUT: &[u8] = include_bytes!("../../../../tests/parity/planar-cut/cut-prism.3mf");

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

fn xml_variant(text: &str, encoding: &str) -> Vec<u8> {
    let declaration = format!("encoding=\"{encoding}\"");
    let typed = text.replacen("encoding=\"UTF-8\"", &declaration, 1);
    match encoding {
        "UTF-8" => {
            let mut bytes = vec![0xEF, 0xBB, 0xBF];
            bytes.extend_from_slice(typed.as_bytes());
            bytes
        }
        "UTF-16" => {
            let declaration = typed.replacen(encoding, "UTF-16", 1);
            let mut bytes = vec![0xFF, 0xFE];
            for unit in declaration.encode_utf16() {
                bytes.extend_from_slice(&unit.to_le_bytes());
            }
            bytes
        }
        "UTF-16BE" => {
            let declaration = typed.replacen("UTF-16BE", "UTF-16", 1);
            let declaration = declaration.replacen("encoding=\"UTF-16\"", "encoding=\"UTF-16\"", 1);
            let mut bytes = vec![0xFE, 0xFF];
            for unit in declaration.encode_utf16() {
                bytes.extend_from_slice(&unit.to_be_bytes());
            }
            bytes
        }
        "ISO-8859-1" => typed.replace("cube10.stl", "café.stl").bytes().collect(),
        "US-ASCII" => typed.replace("cube10.stl", "plain.stl").into_bytes(),
        other => panic!("unsupported encoding {other}"),
    }
}

#[test]
fn xml_declaration_and_bom_encodings_match_native() {
    let Some(runner) = Runner::from_env("s2-encodings") else {
        return;
    };
    let original = String::from_utf8(member(SIMPLE, "Metadata/model_settings.config")).unwrap();
    for (label, encoding, text) in [
        ("enc-utf8-bom", "UTF-8", original.clone()),
        ("enc-utf16le-bom", "UTF-16", original.clone()),
        (
            "enc-utf16be-bom",
            "UTF-16",
            original.replace("encoding=\"UTF-8\"", "encoding=\"UTF-16\""),
        ),
        ("enc-iso-8859-1", "ISO-8859-1", original.clone()),
        ("enc-us-ascii", "US-ASCII", original.clone()),
    ] {
        let bytes = if label == "enc-utf16be-bom" {
            let mut bytes = vec![0xFE, 0xFF];
            for unit in text.encode_utf16() {
                bytes.extend_from_slice(&unit.to_be_bytes());
            }
            bytes
        } else {
            xml_variant(&text, encoding)
        };
        let damaged = replace_members(SIMPLE, &[("Metadata/model_settings.config", Some(bytes))]);
        let (native, _) = compare(
            &runner,
            label,
            ("saved.3mf", &damaged),
            &["--export-3mf", "out.3mf"],
            |_| {},
        );
        assert_eq!(native.code, Some(0), "{label}");
    }
}

#[test]
fn json_and_model_utf8_bom_readers_match_native() {
    let Some(runner) = Runner::from_env("s2-bom") else {
        return;
    };
    for (label, input, member_name) in [
        (
            "bom-project-settings",
            SIMPLE,
            "Metadata/project_settings.config",
        ),
        (
            "bom-filament-sequence",
            CUT,
            "Metadata/filament_sequence.json",
        ),
        (
            "bom-model-settings",
            SIMPLE,
            "Metadata/model_settings.config",
        ),
        ("bom-root-model", SIMPLE, "3D/3dmodel.model"),
    ] {
        let mut bytes = vec![0xEF, 0xBB, 0xBF];
        bytes.extend_from_slice(&member(input, member_name));
        let damaged = replace_members(input, &[(member_name, Some(bytes))]);
        let (native, _) = compare(
            &runner,
            label,
            ("saved.3mf", &damaged),
            &["--export-3mf", "out.3mf"],
            |_| {},
        );
        assert_eq!(native.code, Some(0), "{label}");
    }
}
