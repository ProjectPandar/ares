use std::io::Read;

use super::support::{Runner, compare, replace_members};

const SIMPLE: &[u8] = include_bytes!("../../../../tests/parity/export-stl-saved-project/saved.3mf");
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

#[test]
fn expat_attribute_integers_floats_and_atoi_match_native() {
    let Some(runner) = Runner::from_env("r8-numeric") else {
        return;
    };
    let object = zip::ZipArchive::new(std::io::Cursor::new(SIMPLE))
        .unwrap()
        .file_names()
        .find(|name| name.starts_with("3D/Objects/"))
        .unwrap()
        .to_owned();
    let long_float = text_edit(SIMPLE, &object, |text| {
        let needle = "<vertex x=\"";
        let start = text.find(needle).unwrap() + needle.len();
        let end = text[start..].find('"').unwrap() + start;
        format!(
            "{}{}{}",
            &text[..start],
            "1.0000000596046447753906250000001",
            &text[end..]
        )
    });
    let id_overflow = text_edit(SIMPLE, SETTINGS, |text| {
        text.replacen("<object id=\"2\"", "<object id=\"99999999999\"", 1)
    });
    let id_overflow2 = text_edit(SIMPLE, SETTINGS, |text| {
        text.replacen("<object id=\"2\"", "<object id=\"4294967310\"", 1)
    });
    let negative_stats = text_edit(SIMPLE, SETTINGS, |text| {
        text.replacen("degenerate_facets=\"0\"", "degenerate_facets=\"-1\"", 1)
    });
    let atoi_overflow = text_edit(SIMPLE, SETTINGS, |text| {
        text.replacen(
            "<object id=\"2\">",
            "<object id=\"2\" auto_drop=\"99999999999\">",
            1,
        )
    });
    let atoi_negative = text_edit(SIMPLE, SETTINGS, |text| {
        text.replacen(
            "<object id=\"2\">",
            "<object id=\"2\" auto_drop=\"-4294967310\">",
            1,
        )
    });
    for (label, input, args) in [
        ("vertex-f32-precision", long_float, vec!["--info"]),
        (
            "object-id-spirit-overflow",
            id_overflow,
            vec!["--export-3mf", "out.3mf"],
        ),
        (
            "object-id-spirit-overflow-2",
            id_overflow2,
            vec!["--export-3mf", "out.3mf"],
        ),
        (
            "negative-mesh-statistics",
            negative_stats,
            vec!["--export-3mf", "out.3mf"],
        ),
        (
            "atoi-overflow-bool",
            atoi_overflow,
            vec!["--export-3mf", "out.3mf"],
        ),
        (
            "atoi-negative-overflow-bool",
            atoi_negative,
            vec!["--export-3mf", "out.3mf"],
        ),
    ] {
        let (native, _) = compare(&runner, label, ("saved.3mf", &input), &args, |_| {});
        assert_eq!(native.code, Some(0), "{label}");
    }
}
