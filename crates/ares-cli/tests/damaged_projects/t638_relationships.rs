use std::io::Read;

use super::support::{Runner, compare, replace_members};

const PLAIN: &[u8] = include_bytes!("../../../../tests/parity/export-stl-plain-raw/plain.3mf");
const SAVED: &[u8] = include_bytes!("../../../../tests/parity/export-stl-saved-project/saved.3mf");
const ROOT_MODEL: &str = "3D/3dmodel.model";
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

fn root_relationship(input: &[u8], target: &str) -> Vec<u8> {
    let rels = String::from_utf8(member(input, "_rels/.rels")).unwrap();
    rels.replacen(
        "Target=\"/3D/3dmodel.model\"",
        &format!("Target=\"{target}\""),
        1,
    )
    .into_bytes()
}

fn submodel_relationship(input: &[u8], target: &str) -> Vec<u8> {
    let submodel = submodel_name(input);
    let rels = String::from_utf8(member(input, SUB_RELS)).unwrap();
    rels.replacen(
        &format!("Target=\"/{submodel}\""),
        &format!("Target=\"{target}\""),
        1,
    )
    .into_bytes()
}

fn compare_routes(runner: &Runner, label: &str, input: &[u8]) {
    for (suffix, args) in [
        ("info", &["--info"][..]),
        ("stl", &["--export-stl"][..]),
        ("3mf", &["--export-3mf", "out.3mf"][..]),
    ] {
        let (native, _) = compare(
            runner,
            &format!("{label}-{suffix}"),
            ("saved.3mf", input),
            args,
            |_| {},
        );
        assert_eq!(native.code, Some(0), "{label}-{suffix}");
    }
}

#[test]
fn relative_submodel_relationship_targets_match_native() {
    let Some(runner) = Runner::from_env("t638-relative-subrels") else {
        return;
    };
    let file = submodel_name(SAVED).rsplit('/').next().unwrap().to_owned();
    for (label, target) in [
        ("owner-relative", format!("Objects/{file}")),
        ("model-basename", "3dmodel.model".to_owned()),
        ("dot-model", "./3dmodel.model".to_owned()),
        ("parent-model", "../3D/x.model".to_owned()),
    ] {
        let input = replace_members(
            SAVED,
            &[(SUB_RELS, Some(submodel_relationship(SAVED, &target)))],
        );
        let (native, _) = compare(
            &runner,
            &format!("subrels-{label}-info"),
            ("saved.3mf", &input),
            &["--info"],
            |_| {},
        );
        assert_eq!(native.code, Some(250), "subrels-{label}-info");
        let (native, _) = compare(
            &runner,
            &format!("subrels-{label}-stl"),
            ("saved.3mf", &input),
            &["--export-stl"],
            |_| {},
        );
        assert_eq!(native.code, Some(250), "subrels-{label}-stl");
        let (native, _) = compare(
            &runner,
            &format!("subrels-{label}-3mf"),
            ("saved.3mf", &input),
            &["--export-3mf", "out.3mf"],
            |_| {},
        );
        assert_eq!(native.code, Some(250), "subrels-{label}-3mf");
    }
    for (label, target) in [
        ("owner-relative", format!("Objects/{file}")),
        ("model-basename", "3dmodel.model".to_owned()),
    ] {
        let input = replace_members(
            SAVED,
            &[(SUB_RELS, Some(submodel_relationship(SAVED, &target)))],
        );
        let (native, _) = compare(
            &runner,
            &format!("subrels-{label}-slice"),
            ("saved.3mf", &input),
            &["--slice", "1", "--outputdir", "out"],
            |_| {},
        );
        assert_eq!(native.code, Some(250), "subrels-{label}-slice");
    }
}

#[test]
fn relative_root_relationship_targets_match_native() {
    let Some(runner) = Runner::from_env("t638-relative-root-rels") else {
        return;
    };
    for (label, target) in [
        ("basename", "3dmodel.model"),
        ("dot", "./3dmodel.model"),
        ("parent", "../3D/x.model"),
    ] {
        let input = replace_members(
            PLAIN,
            &[("_rels/.rels", Some(root_relationship(PLAIN, target)))],
        );
        for (suffix, args) in [
            ("info", &["--info"][..]),
            ("stl", &["--export-stl"][..]),
            ("3mf", &["--export-3mf", "out.3mf"][..]),
        ] {
            let (native, _) = compare(
                &runner,
                &format!("root-rels-{label}-{suffix}"),
                ("saved.3mf", &input),
                args,
                |_| {},
            );
            assert_eq!(native.code, Some(250), "root-rels-{label}-{suffix}");
        }
    }
}

#[test]
fn literal_submodel_target_at_package_root_matches_native() {
    let Some(runner) = Runner::from_env("t638-literal-submodel") else {
        return;
    };
    let submodel = submodel_name(SAVED);
    let file = submodel.rsplit('/').next().unwrap();
    let moved = format!("Objects/{file}");
    let model = String::from_utf8(member(SAVED, ROOT_MODEL))
        .unwrap()
        .replace(&format!("/{submodel}"), &moved);
    let input = replace_members(
        SAVED,
        &[
            (&submodel, None),
            (&moved, Some(member(SAVED, &submodel))),
            (ROOT_MODEL, Some(model.into_bytes())),
            (SUB_RELS, Some(submodel_relationship(SAVED, &moved))),
        ],
    );
    compare_routes(&runner, "literal-submodel", &input);
}
