use std::io::Read;

use super::support::{Runner, compare, replace_members};

const PLAIN: &[u8] = include_bytes!("../../../../tests/parity/export-stl-plain-raw/plain.3mf");
const SAVED: &[u8] = include_bytes!("../../../../tests/parity/export-stl-saved-project/saved.3mf");
const ROOT_RELS: &str = "_rels/.rels";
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

fn root_rels_target(input: &[u8], old: &str, new: &str) -> Vec<u8> {
    let rels = String::from_utf8(member(input, ROOT_RELS)).unwrap();
    rels.replacen(
        &format!("Target=\"{old}\""),
        &format!("Target=\"{new}\""),
        1,
    )
    .into_bytes()
}

fn check_success(runner: &Runner, label: &str, input: &[u8], args: &[&str]) {
    let (native, _) = compare(runner, label, ("saved.3mf", input), args, |_| {});
    assert_eq!(native.code, Some(0), "{label}");
}

#[test]
fn start_part_path_outside_model_literal_matches_native() {
    let Some(runner) = Runner::from_env("t638-start-part") else {
        return;
    };
    let custom = "3D/custom_start.model";
    let input = replace_members(
        PLAIN,
        &[
            (
                ROOT_RELS,
                Some(root_rels_target(
                    PLAIN,
                    "/3D/3dmodel.model",
                    "/3D/custom_start.model",
                )),
            ),
            (ROOT_MODEL, None),
            (custom, Some(member(PLAIN, ROOT_MODEL))),
        ],
    );
    for (label, args) in [
        ("start-part-info", &["--info"][..]),
        ("start-part-stl", &["--export-stl"][..]),
        ("start-part-3mf", &["--export-3mf", "out.3mf"][..]),
    ] {
        check_success(&runner, label, &input, args);
    }
}

#[test]
fn case_insensitive_root_model_lookup_matches_native() {
    let Some(runner) = Runner::from_env("t638-root-case") else {
        return;
    };
    let input = replace_members(
        PLAIN,
        &[(
            ROOT_RELS,
            Some(root_rels_target(
                PLAIN,
                "/3D/3dmodel.model",
                "/3D/3DMODEL.MODEL",
            )),
        )],
    );
    for (label, args) in [
        ("root-model-case-info", &["--info"][..]),
        ("root-model-case-3mf", &["--export-3mf", "out.3mf"][..]),
    ] {
        check_success(&runner, label, &input, args);
    }
}

#[test]
fn case_insensitive_submodel_relationships_lookup_matches_native() {
    let Some(runner) = Runner::from_env("t638-subrels-case") else {
        return;
    };
    let renamed = "3D/_RELS/3DMODEL.MODEL.RELS";
    let input = replace_members(
        SAVED,
        &[(SUB_RELS, None), (renamed, Some(member(SAVED, SUB_RELS)))],
    );
    for (label, args) in [
        ("submodel-rels-case-info", &["--info"][..]),
        ("submodel-rels-case-3mf", &["--export-3mf", "out.3mf"][..]),
    ] {
        check_success(&runner, label, &input, args);
    }
}

#[test]
fn case_insensitive_metadata_members_match_native() {
    let Some(runner) = Runner::from_env("t638-metadata-case") else {
        return;
    };
    let model_settings = member(SAVED, "Metadata/model_settings.config");
    let project_settings = member(SAVED, "Metadata/project_settings.config");
    let filament = member(SAVED, "Metadata/filament_sequence.json");
    let input = replace_members(
        SAVED,
        &[
            ("Metadata/model_settings.config", None),
            ("metadata/MODEL_SETTINGS.CONFIG", Some(model_settings)),
            ("Metadata/project_settings.config", None),
            ("METADATA/PROJECT_SETTINGS.CONFIG", Some(project_settings)),
            ("Metadata/filament_sequence.json", None),
            ("metadata/FILAMENT_SEQUENCE.JSON", Some(filament)),
        ],
    );
    for (label, args) in [
        ("metadata-case-info", &["--info"][..]),
        ("metadata-case-3mf", &["--export-3mf", "out.3mf"][..]),
    ] {
        check_success(&runner, label, &input, args);
    }
}

#[test]
fn case_insensitive_root_relationships_lookup_matches_native() {
    let Some(runner) = Runner::from_env("t638-root-rels-case") else {
        return;
    };
    let input = replace_members(
        PLAIN,
        &[
            (ROOT_RELS, None),
            ("_RELS/.RELS", Some(member(PLAIN, ROOT_RELS))),
        ],
    );
    for (label, args) in [
        ("root-rels-case-info", &["--info"][..]),
        ("root-rels-case-3mf", &["--export-3mf", "out.3mf"][..]),
    ] {
        check_success(&runner, label, &input, args);
    }
}
