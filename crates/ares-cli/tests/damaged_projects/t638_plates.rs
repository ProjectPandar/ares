use std::io::Read;

use super::support::{Runner, compare, replace_members};

const PLAIN: &[u8] = include_bytes!("../../../../tests/parity/export-stl-plain-raw/plain.3mf");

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

fn tall_repeated_build(input: &[u8]) -> Vec<u8> {
    let mut model = String::from_utf8(member(input, "3D/3dmodel.model")).unwrap();
    for (old, new) in [
        (
            "<vertex x=\"0\" y=\"0\" z=\"0\"/>",
            "<vertex x=\"-60\" y=\"-60\" z=\"-60\"/>",
        ),
        (
            "<vertex x=\"10\" y=\"0\" z=\"0\"/>",
            "<vertex x=\"60\" y=\"-60\" z=\"-60\"/>",
        ),
        (
            "<vertex x=\"10\" y=\"10\" z=\"0\"/>",
            "<vertex x=\"60\" y=\"60\" z=\"-60\"/>",
        ),
        (
            "<vertex x=\"0\" y=\"10\" z=\"0\"/>",
            "<vertex x=\"-60\" y=\"60\" z=\"-60\"/>",
        ),
        (
            "<vertex x=\"0\" y=\"0\" z=\"10\"/>",
            "<vertex x=\"-60\" y=\"-60\" z=\"60\"/>",
        ),
        (
            "<vertex x=\"10\" y=\"0\" z=\"10\"/>",
            "<vertex x=\"60\" y=\"-60\" z=\"60\"/>",
        ),
        (
            "<vertex x=\"10\" y=\"10\" z=\"10\"/>",
            "<vertex x=\"60\" y=\"60\" z=\"60\"/>",
        ),
        (
            "<vertex x=\"0\" y=\"10\" z=\"10\"/>",
            "<vertex x=\"-60\" y=\"60\" z=\"60\"/>",
        ),
    ] {
        assert!(model.contains(old), "missing plain vertex {old}");
        model = model.replace(old, new);
    }
    model = model.replace(
        "<build><item objectid=\"1\"/></build>",
        "<build><item objectid=\"1\"/><item objectid=\"1\" transform=\"1 0 0 0 1 0 0 0 1 20 0 0\"/></build>",
    );
    replace_members(input, &[("3D/3dmodel.model", Some(model.into_bytes()))])
}

#[test]
fn tall_repeated_build_recycles_trailing_plate_like_native() {
    let Some(runner) = Runner::from_env("t638-tall-build-plates") else {
        return;
    };
    let input = tall_repeated_build(PLAIN);
    let (native, _) = compare(
        &runner,
        "tall-repeated-build-3mf",
        ("saved.3mf", &input),
        &["--export-3mf", "out.3mf"],
        |_| {},
    );
    assert_eq!(native.code, Some(0));
}
