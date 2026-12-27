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

#[test]
fn print_info_keeps_degenerate_facet_meshes_like_native() {
    let Some(runner) = Runner::from_env("s6-print-info") else {
        return;
    };
    let archive = zip::ZipArchive::new(std::io::Cursor::new(SIMPLE)).unwrap();
    let object_name = archive
        .file_names()
        .find(|name| name.starts_with("3D/Objects/"))
        .unwrap()
        .to_owned();
    let text = String::from_utf8(member(SIMPLE, &object_name)).unwrap();
    let start = text.find("<vertex").unwrap();
    let end = text[start..].find("/>").unwrap() + start + 2;
    let element = &text[start..end];
    let duplicated = format!(
        "{}{}{}{}",
        &text[..start],
        element,
        &text[start..end],
        &text[end..]
    );
    let damaged = replace_members(
        SIMPLE,
        &[(object_name.as_str(), Some(duplicated.into_bytes()))],
    );
    let (native, _) = compare(
        &runner,
        "degenerate-print-info",
        ("saved.3mf", &damaged),
        &["--info"],
        |_| {},
    );
    assert_eq!(native.code, Some(0));
}
