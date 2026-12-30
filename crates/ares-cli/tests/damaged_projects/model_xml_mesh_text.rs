use std::io::Read;

use super::support::{Runner, compare, replace_members};

const SHARED: &[u8] = include_bytes!("../../../../tests/parity/shared-mesh-components.3mf");
const MODEL: &str = "3D/3dmodel.model";

fn model_text(input: &[u8]) -> String {
    let mut archive = zip::ZipArchive::new(std::io::Cursor::new(input)).unwrap();
    let mut text = String::new();
    archive
        .by_name(MODEL)
        .unwrap()
        .read_to_string(&mut text)
        .unwrap();
    text
}

fn insert_before(input: &[u8], needle: &str, occurrence: usize) -> Vec<u8> {
    let text = model_text(input);
    let mut from = 0;
    let mut position = 0;
    for _ in 0..=occurrence {
        position = text[from..].find(needle).unwrap() + from;
        from = position + needle.len();
    }
    let bytes = text.as_bytes();
    let mut model = bytes[..position].to_vec();
    model.push(b'!');
    model.extend_from_slice(&bytes[position..]);
    replace_members(input, &[(MODEL, Some(model))])
}

#[test]
fn mesh_text_matches_native() {
    let Some(runner) = Runner::from_env("mesh-text") else {
        return;
    };
    for (label, needle, occurrence) in [
        ("text-before-triangle", "<triangle ", 0),
        ("text-between-triangles", "<triangle ", 1),
        ("text-between-vertices", "<vertex ", 1),
    ] {
        let damaged = insert_before(SHARED, needle, occurrence);
        compare(
            &runner,
            label,
            ("shared.3mf", &damaged),
            &["--info"],
            |_| {},
        );
    }
}
