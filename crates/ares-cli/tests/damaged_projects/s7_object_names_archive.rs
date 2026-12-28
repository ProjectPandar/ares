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
fn saved_3mf_export_keeps_object_name_separators_like_native() {
    let Some(runner) = Runner::from_env("s7-object-names") else {
        return;
    };
    let text = String::from_utf8(member(SIMPLE, "Metadata/model_settings.config")).unwrap();
    for (label, name) in [
        ("name-slash", "a/b"),
        ("name-abs", "/abs"),
        ("name-trailing", "a/"),
    ] {
        let edited = text.replacen(
            "<metadata key=\"name\" value=\"cube10.stl\"/>",
            &format!("<metadata key=\"name\" value=\"{name}\"/>"),
            1,
        );
        let damaged = replace_members(
            SIMPLE,
            &[("Metadata/model_settings.config", Some(edited.into_bytes()))],
        );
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
