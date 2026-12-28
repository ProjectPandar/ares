use std::io::Read;

use super::support::{Runner, compare, replace_members};

const SIMPLE: &[u8] = include_bytes!("../../../../tests/parity/export-stl-saved-project/saved.3mf");
const SEVERAL: &[u8] = include_bytes!("../../../../tests/parity/saved-many-plates/two-objects.3mf");
const MODEL: &str = "3D/3dmodel.model";
const SETTINGS: &str = "Metadata/model_settings.config";
const ROOT_RELS: &str = "_rels/.rels";
const SUB_RELS: &str = "3D/_rels/3dmodel.model.rels";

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
fn expat_declaration_comments_less_than_and_unknown_unit_match() {
    let Some(runner) = Runner::from_env("r-residual-expat") else {
        return;
    };
    let cases = [
        (
            "model-comment-double-hyphen",
            text_edit(SIMPLE, MODEL, |text| {
                text.replacen("?>", "?><!-- a -- b -->", 1)
            }),
            250,
        ),
        (
            "settings-comment-double-hyphen",
            text_edit(SIMPLE, SETTINGS, |text| {
                text.replacen("?>", "?><!-- a -- b -->", 1)
            }),
            250,
        ),
        (
            "root-rels-comment-double-hyphen",
            text_edit(SIMPLE, ROOT_RELS, |text| {
                text.replacen("?>", "?><!-- a -- b -->", 1)
            }),
            250,
        ),
        (
            "model-declaration-less-than",
            text_edit(SIMPLE, MODEL, |text| {
                text.replacen("version=\"1.0\"", "version=\"a < b\"", 1)
            }),
            250,
        ),
        (
            "settings-declaration-less-than",
            text_edit(SIMPLE, SETTINGS, |text| {
                text.replacen("version=\"1.0\"", "version=\"a < b\"", 1)
            }),
            250,
        ),
        (
            "model-unknown-unit-defaults",
            text_edit(SIMPLE, MODEL, |text| {
                text.replacen("unit=\"millimeter\"", "unit=\"café\"", 1)
            }),
            0,
        ),
    ];
    for (label, damaged, expected) in cases {
        let (native, _) = compare(&runner, label, ("saved.3mf", &damaged), &["--info"], |_| {});
        assert_eq!(native.code, Some(expected), "{label}");
    }
}

#[test]
fn damaged_submodel_relationship_errors_keep_prefix_like_native() {
    let Some(runner) = Runner::from_env("r-residual-rels") else {
        return;
    };
    let text = String::from_utf8(member(SEVERAL, SUB_RELS)).unwrap();
    let decl_end = text.find("?>").unwrap() + 2;
    let first_rel = text.find("<Relationship").unwrap();
    let first_rel_end = text[first_rel..].find("/>").unwrap() + first_rel + 2;
    let cases = [
        (
            "subrels-comment-double-hyphen",
            format!("{}<!-- a -- b -->{}", &text[..decl_end], &text[decl_end..]),
        ),
        (
            "subrels-declaration-less-than",
            text.replacen("version=\"1.0\"", "version=\"a < b\"", 1),
        ),
        (
            "subrels-unknown-entity",
            format!("{}&foo;{}", &text[..decl_end], &text[decl_end..]),
        ),
        (
            "subrels-charref-zero",
            format!("{}a&#0;b{}", &text[..decl_end], &text[decl_end..]),
        ),
        (
            "subrels-charref-control",
            format!("{}a&#1;b&#xFFFF;{}", &text[..decl_end], &text[decl_end..]),
        ),
        (
            "subrels-less-than-attribute",
            text.replacen("Target=\"/", "Target=\"a < b/", 1),
        ),
        (
            "subrels-duplicate-attribute",
            text.replacen("Target=\"/", "Target=\"/x\" Target=\"/", 1),
        ),
        (
            "subrels-root-duplicate-attribute",
            text.replacen("xmlns=\"", "xmlns=\"x\" xmlns=\"", 1),
        ),
        (
            "subrels-root-less-than-attribute",
            text.replacen("xmlns=\"", "xmlns=\"a < b", 1),
        ),
        (
            "subrels-malformed-attribute",
            text.replacen("xmlns=\"", "xmlns=\"x\" =\"x", 1),
        ),
    ];
    for (label, mutated) in cases {
        let damaged = replace_members(SEVERAL, &[(SUB_RELS, Some(mutated.into_bytes()))]);
        let (native, _) = compare(&runner, label, ("saved.3mf", &damaged), &["--info"], |_| {});
        assert_eq!(native.code, Some(0), "{label}");
    }
    let _ = (first_rel, first_rel_end);
}
