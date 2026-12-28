use std::io::Read;

use super::support::{Runner, compare, replace_members};

const SIMPLE: &[u8] = include_bytes!("../../../../tests/parity/export-stl-saved-project/saved.3mf");
const SEVERAL: &[u8] = include_bytes!("../../../../tests/parity/saved-many-plates/two-objects.3mf");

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

fn object_name(input: &[u8]) -> String {
    let archive = zip::ZipArchive::new(std::io::Cursor::new(input)).unwrap();
    archive
        .file_names()
        .find(|name| name.starts_with("3D/Objects/"))
        .unwrap()
        .to_owned()
}

#[test]
fn geometry_less_saved_exports_match_native() {
    let Some(runner) = Runner::from_env("s8-geometry-less") else {
        return;
    };
    let no_sub_rels = replace_members(SIMPLE, &[("3D/_rels/3dmodel.model.rels", None)]);
    let text = String::from_utf8(member(SIMPLE, "3D/3dmodel.model")).unwrap();
    let start = text.find("<component ").unwrap();
    let end = text[start..].find("/>").unwrap() + start + 2;
    let no_component = replace_members(
        SIMPLE,
        &[(
            "3D/3dmodel.model",
            Some(format!("{}{}", &text[..start], &text[end..]).into_bytes()),
        )],
    );
    let object = object_name(SIMPLE);
    let wrong_id = replace_members(
        SIMPLE,
        &[(
            object.as_str(),
            Some(
                String::from_utf8(member(SIMPLE, &object))
                    .unwrap()
                    .replacen("<object id=\"1\"", "<object id=\"99999\"", 1)
                    .into_bytes(),
            ),
        )],
    );
    let empty_sub_rels =
        replace_members(SIMPLE, &[("3D/_rels/3dmodel.model.rels", Some(Vec::new()))]);
    let several_no_rels = replace_members(SEVERAL, &[("3D/_rels/3dmodel.model.rels", None)]);
    for (label, input, args) in [
        (
            "simple-no-sub-rels-export-stl",
            no_sub_rels,
            vec!["--outputdir", "out", "--arrange", "0", "--export-stl"],
        ),
        (
            "simple-no-component-export-stl",
            no_component,
            vec!["--outputdir", "out", "--arrange", "0", "--export-stl"],
        ),
        (
            "simple-wrong-object-id-export-stl",
            wrong_id,
            vec!["--outputdir", "out", "--arrange", "0", "--export-stl"],
        ),
        (
            "simple-empty-sub-rels-info",
            empty_sub_rels.clone(),
            vec!["--info"],
        ),
        (
            "simple-empty-sub-rels-export-3mf",
            empty_sub_rels,
            vec!["--export-3mf", "out.3mf"],
        ),
        (
            "several-no-sub-rels-export-3mf",
            several_no_rels,
            vec!["--export-3mf", "out.3mf"],
        ),
    ] {
        let (native, _) = compare(&runner, label, ("saved.3mf", &input), &args, |_| {});
        assert_eq!(native.code, Some(0), "{label}");
    }
}
