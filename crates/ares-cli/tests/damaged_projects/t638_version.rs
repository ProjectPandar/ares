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

fn newer_model(input: &[u8], invalid_object_type: bool) -> Vec<u8> {
    let mut model = String::from_utf8(member(input, "3D/3dmodel.model")).unwrap();
    model = model.replace(
        "<resources>",
        "<metadata name=\"Application\">BambuStudio-02.06.00.51</metadata><resources>",
    );
    if invalid_object_type {
        model = model.replace(
            "<object id=\"1\" name=\"cube\">",
            "<object id=\"1\" name=\"cube\" type=\"surface\">",
        );
    }
    replace_members(input, &[("3D/3dmodel.model", Some(model.into_bytes()))])
}

#[test]
fn newer_version_with_invalid_model_fails_model_load_first() {
    let Some(runner) = Runner::from_env("t638-version-order") else {
        return;
    };
    let invalid = newer_model(PLAIN, true);
    let valid = newer_model(PLAIN, false);
    for (label, input, expected) in [("invalid", &invalid, 250), ("valid", &valid, 232)] {
        for (suffix, args) in [
            ("info", &["--info"][..]),
            ("stl", &["--export-stl"][..]),
            ("3mf", &["--export-3mf", "out.3mf"][..]),
            ("slice", &["--slice", "1", "--outputdir", "out"][..]),
        ] {
            let (native, _) = compare(
                &runner,
                &format!("{label}-{suffix}"),
                ("saved.3mf", input),
                args,
                |_| {},
            );
            assert_eq!(native.code, Some(expected), "{label}-{suffix}");
        }
    }
}
