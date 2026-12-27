use std::io::Read;

use super::support::{Runner, compare, replace_members};

const SIMPLE: &[u8] = include_bytes!("../../../../tests/parity/export-stl-saved-project/saved.3mf");
const MODEL: &str = "3D/3dmodel.model";
const SUB_RELS: &str = "3D/_rels/3dmodel.model.rels";
const SLICE_INFO: &str = "Metadata/slice_info.config";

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

fn submodel_name(input: &[u8]) -> String {
    let mut archive = zip::ZipArchive::new(std::io::Cursor::new(input)).unwrap();
    for index in 0..archive.len() {
        let entry = archive.by_index(index).unwrap();
        if entry.name().starts_with("3D/Objects/") && entry.name().ends_with(".model") {
            return entry.name().to_owned();
        }
    }
    panic!("submodel member not found");
}

fn relationship_whitespace(inserted: &str) -> Vec<u8> {
    let original = submodel_name(SIMPLE);
    let renamed = "3D/Objects/a b.model";
    let model = String::from_utf8(member(SIMPLE, MODEL))
        .unwrap()
        .replacen(&original, renamed, 1);
    let rels = String::from_utf8(member(SIMPLE, SUB_RELS))
        .unwrap()
        .replacen(
            &format!("/{original}"),
            &format!("/3D/Objects/a{inserted}b.model"),
            1,
        );
    replace_members(
        SIMPLE,
        &[
            (&original, None),
            (renamed, Some(member(SIMPLE, &original))),
            (MODEL, Some(model.into_bytes())),
            (SUB_RELS, Some(rels.into_bytes())),
        ],
    )
}

#[test]
fn relationship_and_slice_info_attributes_use_expat_rules() {
    let Some(runner) = Runner::from_env("review-e-normalizer") else {
        return;
    };
    for (label, input) in [
        ("subrels-raw-tab", relationship_whitespace("\t")),
        ("subrels-raw-crlf", relationship_whitespace("\r\n")),
    ] {
        let (native, _) = compare(&runner, label, ("saved.3mf", &input), &["--info"], |_| {});
        assert_eq!(native.code, Some(0), "{label}");
    }
    let entity_input = {
        let original = submodel_name(SIMPLE);
        let renamed = "3D/Objects/a b.model";
        let model = String::from_utf8(member(SIMPLE, MODEL))
            .unwrap()
            .replacen(&original, renamed, 1);
        let rels = String::from_utf8(member(SIMPLE, SUB_RELS)).unwrap();
        let decl_end = rels.find("?>").unwrap() + 2;
        let rels = format!(
            "{}<!DOCTYPE Relationships [<!ENTITY e \" \">]>{}",
            &rels[..decl_end],
            &rels[decl_end..]
        )
        .replacen(&format!("/{original}"), "/3D/Objects/a&e;b.model", 1);
        replace_members(
            SIMPLE,
            &[
                (&original, None),
                (renamed, Some(member(SIMPLE, &original))),
                (MODEL, Some(model.into_bytes())),
                (SUB_RELS, Some(rels.into_bytes())),
            ],
        )
    };
    let (native, _) = compare(
        &runner,
        "subrels-entity-space",
        ("saved.3mf", &entity_input),
        &["--info"],
        |_| {},
    );
    assert_eq!(native.code, Some(0));
    let slice_info = String::from_utf8(member(SIMPLE, SLICE_INFO)).unwrap();
    for (label, value) in [
        ("slice-info-raw-tab", "a\tb"),
        ("slice-info-raw-crlf", "a\r\nb"),
        ("slice-info-charref", "a&#10;b"),
    ] {
        let input = replace_members(
            SIMPLE,
            &[(
                SLICE_INFO,
                Some(
                    slice_info
                        .replacen("value=\"02.06.00.51\"", &format!("value=\"{value}\""), 1)
                        .into_bytes(),
                ),
            )],
        );
        let (native, _) = compare(&runner, label, ("saved.3mf", &input), &["--info"], |_| {});
        assert_eq!(native.code, Some(0), "{label}");
    }
}
