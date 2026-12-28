use std::io::Read;

use super::support::{Runner, compare, replace_members};

const SEVERAL: &[u8] = include_bytes!("../../../../tests/parity/saved-many-plates/two-objects.3mf");
const RELS: &str = "3D/_rels/3dmodel.model.rels";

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
fn damaged_submodel_relationships_keep_entries_read_before_error() {
    let Some(runner) = Runner::from_env("r11-relationships") else {
        return;
    };
    let text = String::from_utf8(member(SEVERAL, RELS)).unwrap();
    let first_end = text.find("/>").unwrap() + 2;
    let damaged = replace_members(
        SEVERAL,
        &[(
            RELS,
            Some(format!("{}<broken", &text[..first_end]).into_bytes()),
        )],
    );
    let (native, _) = compare(
        &runner,
        "subrels-prefix-kept",
        ("saved.3mf", &damaged),
        &["--info"],
        |_| {},
    );
    assert_eq!(native.code, Some(0));
}
