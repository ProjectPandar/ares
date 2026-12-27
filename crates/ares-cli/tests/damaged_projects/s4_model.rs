use std::io::Read;

use super::support::{Runner, compare, replace_members};

const SIMPLE: &[u8] = include_bytes!("../../../../tests/parity/export-stl-saved-project/saved.3mf");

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

fn object_model_name(input: &[u8]) -> String {
    let archive = zip::ZipArchive::new(std::io::Cursor::new(input)).unwrap();
    archive
        .file_names()
        .find(|name| name.starts_with("3D/Objects/"))
        .unwrap()
        .to_owned()
}

fn edit(input: &[u8], name: &str, edit: impl Fn(&str) -> String) -> Vec<u8> {
    let text = String::from_utf8(member(input, name)).unwrap();
    replace_members(input, &[(name, Some(edit(&text).into_bytes()))])
}

#[test]
fn model_numeric_prefixes_and_spaces_match_native() {
    let Some(runner) = Runner::from_env("s4-model-numeric") else {
        return;
    };
    let object_name = object_model_name(SIMPLE);
    let cases = [
        (
            "vertex-x-text",
            object_name.clone(),
            "<vertex x=\"".to_owned(),
            "<vertex x=\"abc".to_owned(),
        ),
        (
            "vertex-x-comma",
            object_name.clone(),
            "<vertex x=\"".to_owned(),
            "<vertex x=\"1,5".to_owned(),
        ),
        (
            "vertex-x-spaces",
            object_name.clone(),
            "<vertex x=\"".to_owned(),
            "<vertex x=\" 1 ".to_owned(),
        ),
        (
            "triangle-v1-text",
            object_name.clone(),
            "<triangle v1=\"".to_owned(),
            "<triangle v1=\"abc".to_owned(),
        ),
        (
            "triangle-v1-comma",
            object_name.clone(),
            "<triangle v1=\"".to_owned(),
            "<triangle v1=\"1,5".to_owned(),
        ),
        (
            "object-id-text",
            object_name.clone(),
            "<object id=\"".to_owned(),
            "<object id=\"abc".to_owned(),
        ),
        (
            "object-id-huge",
            object_name.clone(),
            "<object id=\"".to_owned(),
            "<object id=\"999999999999999999".to_owned(),
        ),
    ];
    for (label, name, needle, replacement) in cases {
        let damaged = edit(SIMPLE, &name, |text| {
            let index = text.find(&needle).unwrap() + needle.len();
            let end = text[index..].find('"').unwrap() + index;
            format!(
                "{}{}{}",
                &text[..index],
                &replacement[needle.len()..],
                &text[end..]
            )
        });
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
fn model_transform_token_rules_match_native() {
    let Some(runner) = Runner::from_env("s4-model-transform") else {
        return;
    };
    for (label, needle, replacement) in [
        ("transform-text", "transform=\"1 ", "transform=\"abc "),
        (
            "transform-extra",
            "transform=\"1 0 0 0 1 0 0 0 1 0 0 0\"",
            "transform=\"1 0 0 0 1 0 0 0 1 0 0 0 0\"",
        ),
        (
            "transform-missing",
            "transform=\"1 0 0 0 1 0 0 0 1 0 0 0\"",
            "transform=\"1 0 0 0 1 0 0 0 1 0 0\"",
        ),
        (
            "transform-edge-space",
            "transform=\"1 0 0 0 1 0 0 0 1 0 0 0\"",
            "transform=\" 1 0 0 0 1 0 0 0 1 0 0 0\"",
        ),
    ] {
        let damaged = edit(SIMPLE, "3D/3dmodel.model", |text| {
            text.replacen(needle, replacement, 1)
        });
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
