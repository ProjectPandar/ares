use std::fs;
use std::io::{Cursor, Read, Write};
use std::path::Path;
use std::process::Command;

use ares_core::{
    ConfigOverrides, GuiProfileSliceRequest, LoadStrategy, Placement, PlaterSession,
    ProfileSliceRequest,
};
use serde_json::json;
use zip::write::SimpleFileOptions;
use zip::{ZipArchive, ZipWriter};

use super::super::compare_archive_members;
use super::normalized_archive;
use crate::OrcaRunner;
use crate::runner::repo_root;

const PROJECTS: [&str; 3] = [
    "tests/parity/export-stl-saved-project/saved-unnamed.3mf",
    "tests/parity/saved-many-plates/images-on-first-plate.3mf",
    "tests/parity/planar-cut/cut-prism.3mf",
];

const AUXILIARIES: &[(&str, &[u8])] = &[
    ("Auxiliaries/Model Pictures/a.png", b"model-picture"),
    ("Auxiliaries/Others/readme.txt", b"readme"),
    ("Auxiliaries/Others/deep/folder/doc.pdf", b"nested-document"),
    ("Auxiliaries/.thumbnails/x.png", b"extra-thumbnail"),
    (
        "Auxiliaries/.thumbnails/thumbnail_3mf.png",
        b"cover-thumbnail",
    ),
    ("Auxiliaries/a.txt", b"top-auxiliary"),
    ("Auxiliaries/Others/UPPER.TXT", b"inner-uppercase"),
    ("Auxiliaries/Others/模型 说明.pdf", b"unicode-document"),
];

const DROPPED: &[(&str, &[u8])] = &[
    ("Auxiliaries/Others/empty.txt", b""),
    ("AUXILIARIES/Others/upper-dir.txt", b"upper-prefix"),
    ("Metadata/plate_7.json", b"{}"),
    ("Metadata/plate_7.gcode", b"g7"),
    ("Metadata/plate_7.gcode.md5", b"d7"),
    ("Metadata/mix.json", b"{}"),
    ("METADATA/PLATE_1.JSON", b"{}"),
];

fn with_members(project: &str) -> Vec<u8> {
    let source = fs::read(repo_root().join(project)).unwrap();
    let mut input = ZipArchive::new(Cursor::new(source)).unwrap();
    let mut output = ZipWriter::new(Cursor::new(Vec::new()));
    for index in 0..input.len() {
        let mut entry = input.by_index(index).unwrap();
        let name = entry.name().to_owned();
        let mut bytes = Vec::new();
        entry.read_to_end(&mut bytes).unwrap();
        output
            .start_file(name, SimpleFileOptions::default())
            .unwrap();
        output.write_all(&bytes).unwrap();
    }
    for (name, bytes) in AUXILIARIES.iter().chain(DROPPED) {
        output
            .start_file(*name, SimpleFileOptions::default())
            .unwrap();
        output.write_all(bytes).unwrap();
    }
    output.finish().unwrap().into_inner()
}

fn members(bytes: &[u8]) -> Vec<(String, Vec<u8>)> {
    let mut archive = ZipArchive::new(Cursor::new(bytes)).unwrap();
    (0..archive.len())
        .map(|index| {
            let mut entry = archive.by_index(index).unwrap();
            let mut body = Vec::new();
            entry.read_to_end(&mut body).unwrap();
            (entry.name().to_owned(), body)
        })
        .collect()
}

const DAMAGED_CRC: &str = "tests/parity/saved-extra-members/crc.3mf";
const DAMAGED_AUXILIARY: &str = "Auxiliaries/Others/a.txt";

fn without_damaged_member(members: Vec<(String, Vec<u8>)>) -> Vec<(String, Vec<u8>)> {
    members
        .into_iter()
        .filter(|(name, _)| name != DAMAGED_AUXILIARY)
        .collect()
}

fn invoke(bin: &Path, dir: &Path, flags: &[&str]) -> std::process::Output {
    let path = dir.join("export.3mf");
    let _ = fs::remove_file(&path);
    Command::new(bin)
        .current_dir(dir)
        .env_remove("DISPLAY")
        .env_remove("WAYLAND_DISPLAY")
        .args(["--debug", "0"])
        .args(flags)
        .args(["--export-3mf", "export.3mf", "input.3mf"])
        .output()
        .unwrap()
}

fn assert_retained(members: &[(String, Vec<u8>)]) {
    for (name, bytes) in AUXILIARIES {
        let found = members
            .iter()
            .find(|(candidate, _)| candidate == name)
            .unwrap_or_else(|| panic!("missing {name}"));
        assert_eq!(found.1, *bytes, "{name}");
    }
    for (name, _) in DROPPED {
        assert!(
            members.iter().all(|(candidate, _)| candidate != name),
            "{name} should be dropped"
        );
    }
    assert_eq!(
        members
            .iter()
            .filter(|(name, _)| name.starts_with("Auxiliaries/"))
            .count(),
        AUXILIARIES.len()
    );
}

#[test]
fn saved_project_extra_members_match_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = runner.work_dir().join("saved-extra-members");
    for (project_index, project) in PROJECTS.iter().enumerate() {
        let input = with_members(project);
        for (label, flags) in [("unsliced", &[][..]), ("sliced", &["--slice", "0"][..])] {
            let dir = root.join(format!("{project_index}-{label}"));
            fs::create_dir_all(&dir).unwrap();
            fs::write(dir.join("input.3mf"), &input).unwrap();
            let path = dir.join("export.3mf");
            let native = invoke(runner.bin(), &dir, flags);
            assert!(
                native.status.success(),
                "Native failed for {project}/{label}: {}",
                String::from_utf8_lossy(&native.stderr)
            );
            let expected = normalized_archive(&path);
            let ares = invoke(Path::new(env!("CARGO_BIN_EXE_ares")), &dir, flags);
            assert_eq!(
                ares.status.code(),
                native.status.code(),
                "Ares failed for {project}/{label}: {}",
                String::from_utf8_lossy(&ares.stderr)
            );
            let actual = normalized_archive(&path);
            assert_retained(&expected);
            assert_retained(&actual);
            compare_archive_members(&expected, &actual, &path);
        }
    }
}

fn catalog() -> String {
    json!({"vendors": [{
        "id": "Creality",
        "index": {
            "name": "Creality",
            "machine_model_list": [{"name": "Creality Ender-3", "sub_path": "model.json"}],
            "machine_list": [{"sub_path": "printer.json"}],
            "process_list": [{"sub_path": "process.json"}],
            "filament_list": [{"sub_path": "pla.json"}]
        },
        "files": {
            "model.json": {"name": "Creality Ender-3", "nozzle_diameter": "0.4"},
            "printer.json": {
                "type": "machine",
                "name": "Creality Ender-3 0.4 nozzle",
                "from": "system",
                "instantiation": "true",
                "printer_model": "Creality Ender-3",
                "printer_variant": "0.4",
                "single_extruder_multi_material": "1",
                "nozzle_diameter": [0.4],
                "printable_area": ["0x0", "220x0", "220x220", "0x220"]
            },
            "process.json": {
                "type": "process",
                "name": "0.20mm Standard @Creality Ender3 0.4",
                "from": "system",
                "instantiation": "true",
                "print_compatible_printers": ["Creality Ender-3 0.4 nozzle"]
            },
            "pla.json": {
                "type": "filament",
                "name": "Creality Generic PLA",
                "from": "system",
                "instantiation": "true"
            }
        }
    }], "imports": []})
    .to_string()
}

fn assert_scene_auxiliaries(saved: &[u8]) {
    let saved_members = members(saved);
    assert_retained(&saved_members);
    let relationships = saved_members
        .iter()
        .find(|(name, _)| name == "_rels/.rels")
        .map(|(_, bytes)| String::from_utf8_lossy(bytes))
        .unwrap();
    assert!(
        relationships.contains("/Auxiliaries/.thumbnails/thumbnail_3mf.png"),
        "cover relationship missing: {relationships}"
    );
}

#[test]
fn scene_save_keeps_opened_project_auxiliaries() {
    let input = with_members(PROJECTS[0]);
    let session = PlaterSession::load(input.clone()).unwrap();
    let saved = session.save_project(&ConfigOverrides::default()).unwrap();
    assert_scene_auxiliaries(&saved);
    let reopened = PlaterSession::load(saved.clone()).unwrap();
    let resaved = reopened.save_project(&ConfigOverrides::default()).unwrap();
    assert_scene_auxiliaries(&resaved);
}

#[tokio::test]
async fn browser_import_and_profile_save_keep_auxiliaries() {
    let input = with_members(PROJECTS[0]);
    let catalog = catalog();
    let request = ProfileSliceRequest {
        filename: "input.3mf",
        catalog_json: &catalog,
        selection_json: r#"{"from_project":true,"load_and_select":"always"}"#,
        plate: None,
        overrides: &ConfigOverrides::default(),
        placement: Placement::None,
    };
    let imported = ares_core::import_three_mf(
        input.clone(),
        LoadStrategy::LOAD_MODEL | LoadStrategy::LOAD_CONFIG | LoadStrategy::LOAD_AUXILIARY,
        request,
    )
    .await
    .unwrap();
    let session =
        PlaterSession::from_import_with_presets(imported, "input.3mf", &catalog, &[]).unwrap();
    let saved = session.save_project(&ConfigOverrides::default()).unwrap();
    assert_scene_auxiliaries(&saved);

    let session = PlaterSession::load_with_profiles(input, GuiProfileSliceRequest(request))
        .await
        .unwrap();
    let saved = session
        .save_project_with_profiles(GuiProfileSliceRequest(request))
        .unwrap();
    assert_scene_auxiliaries(&saved);
}

#[test]
fn damaged_auxiliary_member_does_not_refuse() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let input = fs::read(repo_root().join(DAMAGED_CRC)).unwrap();
    let root = runner.work_dir().join("damaged-auxiliary");
    for (label, flags) in [("unsliced", &[][..]), ("sliced", &["--slice", "0"][..])] {
        let dir = root.join(label);
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("input.3mf"), &input).unwrap();
        let path = dir.join("export.3mf");
        let native = invoke(runner.bin(), &dir, flags);
        assert!(
            native.status.success(),
            "Native failed for {label}: {}",
            String::from_utf8_lossy(&native.stderr)
        );
        let expected = normalized_archive(&path);
        let ares = invoke(Path::new(env!("CARGO_BIN_EXE_ares")), &dir, flags);
        assert!(
            ares.status.success(),
            "Ares failed for {label}: {}",
            String::from_utf8_lossy(&ares.stderr)
        );
        let actual = normalized_archive(&path);
        let native_damaged = expected
            .iter()
            .find(|(name, _)| name == DAMAGED_AUXILIARY)
            .map(|(_, bytes)| bytes.clone());
        let ares_damaged = actual
            .iter()
            .find(|(name, _)| name == DAMAGED_AUXILIARY)
            .map(|(_, bytes)| bytes.clone());
        if let (Some(native_bytes), Some(ares_bytes)) = (native_damaged, ares_damaged) {
            assert_eq!(ares_bytes, native_bytes, "{label} damaged bytes");
        }
        compare_archive_members(
            &without_damaged_member(expected),
            &without_damaged_member(actual),
            &path,
        );
    }
    let session = PlaterSession::load(input)
        .unwrap_or_else(|error| panic!("PlaterSession::load damaged project: {error}"));
    let saved = session.save_project(&ConfigOverrides::default()).unwrap();
    let saved_members = members(&saved);
    assert!(
        saved_members
            .iter()
            .any(|(name, _)| name == "Metadata/model_settings.config"),
        "saved project missing model settings"
    );
}
