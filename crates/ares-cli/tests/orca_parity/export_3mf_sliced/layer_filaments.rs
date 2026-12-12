#![cfg(target_os = "linux")]

//! Sliced export `slice_info.config` layer filament lists: the
//! per-layer extruder sets from the emitter tool ordering, merged
//! into ranges (`GCode.cpp:4964-5015`, written at
//! `bbs_3mf.cpp:8967-8989`).

use std::{fs, path::Path};

use serde_json::{Value, json};

use super::super::super::export_3mf_sliced::comparator;
use super::super::super::export_3mf_sliced::two_slot_archive::{
    SECOND_TRANSLATION, SETTINGS, TRANSLATION, TWO_FILAMENTS, export, saved_project,
};
use super::super::super::export_3mf_sliced::uptodate::installed_ares;
use super::super::super::export_3mf_sliced::{invoke, read_members};
use super::super::super::export_3mf_sliced_rejection::{multiobject_project, rewrite_project};
use super::plate_filaments::{SupportProjectSpec, normalized_lines, support_project};
use crate::OrcaRunner;

fn slice_info(members: &[comparator::Member]) -> Vec<u8> {
    members
        .iter()
        .find(|entry| entry.name == "Metadata/slice_info.config")
        .map(|entry| entry.bytes.clone())
        .unwrap()
}

fn assert_slice_info_equal(native: &[comparator::Member], ares: &[comparator::Member]) {
    assert_eq!(
        slice_info(native),
        slice_info(ares),
        "slice_info.config: native {:?} ares {:?}",
        String::from_utf8_lossy(&slice_info(native)),
        String::from_utf8_lossy(&slice_info(ares))
    );
}

fn sliced_pair(
    runner: &OrcaRunner,
    root: &Path,
    project: &[u8],
) -> (Vec<comparator::Member>, Vec<comparator::Member>) {
    let mut dumps = Vec::new();
    for (side, bin) in [
        ("native", runner.bin().to_path_buf()),
        ("ares", installed_ares(root)),
    ] {
        let cwd = root.join(side).join("cwd");
        fs::create_dir_all(&cwd).unwrap();
        fs::write(cwd.join("saved.3mf"), project).unwrap();
        assert_eq!(
            invoke(
                &bin,
                &cwd,
                &["--slice", "1", "--export-3mf", "export.3mf", "saved.3mf"]
            ),
            Some(0),
            "{side} sliced export in {cwd:?}"
        );
        dumps.push(read_members(&cwd.join("export.3mf")));
    }
    let mut dumps = dumps.into_iter();
    let native = dumps.next().unwrap();
    let ares = dumps.next().unwrap();
    (native, ares)
}

fn prism_pair(
    runner: &OrcaRunner,
    root: &Path,
    project: &[u8],
) -> (Vec<comparator::Member>, Vec<comparator::Member>) {
    let native = export(
        runner.bin(),
        &root.join("native/cwd"),
        project,
        "Native",
        (2, TRANSLATION),
    );
    let ares = export(
        Path::new(env!("CARGO_BIN_EXE_ares")),
        &root.join("ares/cwd"),
        project,
        "Ares",
        (2, TRANSLATION),
    );
    (native, ares)
}

#[test]
fn support_only_layer_filament_lists_match_slice_info() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = runner.work_dir();
    let project = support_project(
        &runner,
        root,
        SupportProjectSpec {
            prime_tower: false,
            tower_filament: 0,
            filaments: 2,
            interface_filament: 0,
        },
    );
    let (native, ares) = sliced_pair(&runner, root, &project);
    let mut native_names: Vec<_> = native.iter().map(|entry| entry.name.clone()).collect();
    let mut ares_names: Vec<_> = ares.iter().map(|entry| entry.name.clone()).collect();
    native_names.sort();
    ares_names.sort();
    assert_eq!(native_names, ares_names, "member names");
    assert_slice_info_equal(&native, &ares);
    let gcode = |members: &[comparator::Member]| {
        members
            .iter()
            .find(|entry| entry.name == "Metadata/plate_1.gcode")
            .unwrap()
            .bytes
            .clone()
    };
    assert_eq!(
        normalized_lines(&gcode(&native)),
        normalized_lines(&gcode(&ares)),
        "plate G-code (banner-normalized)"
    );
}

#[test]
fn prime_tower_layer_filament_lists_match_slice_info() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = runner.work_dir();
    let project = tower_project(&runner, root);
    let (native, ares) = prism_pair(&runner, root, &project);
    assert_slice_info_equal(&native, &ares);
}

#[test]
fn by_object_layer_filament_lists_match_slice_info() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = runner.work_dir();
    let project = byobject_project(&runner, root);
    let (native, ares) = prism_pair(&runner, root, &project);
    assert_slice_info_equal(&native, &ares);
}

#[test]
fn three_object_by_object_layer_filament_lists_match_slice_info() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = runner.work_dir();
    let project = three_prism_project(&runner, root);
    let (native, ares) = sliced_pair(&runner, root, &project);
    assert_slice_info_equal(&native, &ares);
}

fn tower_project(runner: &OrcaRunner, root: &Path) -> Vec<u8> {
    use super::super::super::export_3mf_sliced::saved_build_transforms::prism_stl;
    use super::super::super::export_3mf_sliced::write_inputs;
    const STL: &str = "3mf-export.stl";
    const PROJECT: &str = "saved.3mf";
    let cwd = root.join("tower-source/cwd");
    fs::create_dir_all(&cwd).unwrap();
    write_inputs(&cwd);
    fs::write(cwd.join(STL), prism_stl()).unwrap();
    let process = cwd.join("process.json");
    let mut config: Value = serde_json::from_slice(&fs::read(&process).unwrap()).unwrap();
    config["brim_type"] = json!("no_brim");
    config["enable_prime_tower"] = json!("1");
    config["wipe_tower_filament"] = json!("3");
    fs::write(process, serde_json::to_vec(&config).unwrap()).unwrap();
    let argv = [
        "--load-settings",
        "machine.json;process.json",
        "--load-filaments",
        "filament.json;filament.json;filament.json",
        "--export-3mf",
        PROJECT,
        STL,
    ];
    assert_eq!(
        invoke(runner.bin(), &cwd, &argv),
        Some(0),
        "tower source export"
    );
    let source = fs::read(cwd.join(PROJECT)).unwrap();
    let source = rewrite_project(&source, |name, text| {
        if name != "3D/3dmodel.model" {
            return text.to_owned();
        }
        let item = text.lines().find(|line| line.contains("<item ")).unwrap();
        let (_, attr) = item.split_once("transform=\"").unwrap();
        let (old, _) = attr.split_once('"').unwrap();
        text.replace(item, &item.replace(old, TRANSLATION))
    });
    let source = multiobject_project(&source, false);
    let entry = "key=\"extruder\" value=\"1\"";
    rewrite_project(&source, |name, text| match name {
        SETTINGS => {
            assert_eq!(text.matches(entry).count(), 2, "extruder entries: {text}");
            let first = text.find(entry).unwrap();
            let second = text[first + entry.len()..].find(entry).unwrap() + first + entry.len();
            format!(
                "{}{}{}",
                &text[..second],
                "key=\"extruder\" value=\"2\"",
                &text[second + entry.len()..]
            )
        }
        "3D/3dmodel.model" => {
            let second = text
                .lines()
                .find(|line| line.contains("<item ") && line.contains("objectid=\"3\""))
                .unwrap();
            assert!(second.contains(TRANSLATION), "second item: {second}");
            text.replace(second, &second.replace(TRANSLATION, SECOND_TRANSLATION))
        }
        _ => text.to_owned(),
    })
}

fn byobject_project(runner: &OrcaRunner, root: &Path) -> Vec<u8> {
    let source = saved_project(
        runner.bin(),
        &root.join("source/cwd"),
        TWO_FILAMENTS,
        TRANSLATION,
    );
    let source = multiobject_project(&source, false);
    let entry = "key=\"extruder\" value=\"1\"";
    let project = rewrite_project(&source, |name, text| match name {
        SETTINGS => {
            assert_eq!(text.matches(entry).count(), 2, "extruder entries: {text}");
            let first = text.find(entry).unwrap();
            let second = text[first + entry.len()..].find(entry).unwrap() + first + entry.len();
            format!(
                "{}{}{}",
                &text[..second],
                "key=\"extruder\" value=\"2\"",
                &text[second + entry.len()..]
            )
        }
        "Metadata/project_settings.config" => {
            let mut config: Value = serde_json::from_str(text).unwrap();
            config["print_sequence"] = json!("by object");
            serde_json::to_string(&config).unwrap()
        }
        "3D/3dmodel.model" => {
            let second = text
                .lines()
                .find(|line| line.contains("<item ") && line.contains("objectid=\"3\""))
                .unwrap();
            assert!(second.contains(TRANSLATION), "second item: {second}");
            text.replace(second, &second.replace(TRANSLATION, SECOND_TRANSLATION))
        }
        _ => text.to_owned(),
    });
    let resave = root.join("resave/cwd");
    fs::create_dir_all(&resave).unwrap();
    fs::write(resave.join("saved.3mf"), &project).unwrap();
    assert_eq!(
        invoke(
            runner.bin(),
            &resave,
            &["--arrange", "0", "--export-3mf", "resaved.3mf", "saved.3mf"]
        ),
        Some(0),
        "native resave in {resave:?}"
    );
    fs::read(resave.join("resaved.3mf")).unwrap()
}

fn three_prism_project(runner: &OrcaRunner, root: &Path) -> Vec<u8> {
    let source = saved_project(
        runner.bin(),
        &root.join("three-prism-source/cwd"),
        "filament.json;filament.json;filament.json",
        TRANSLATION,
    );
    let source = multiobject_project(&source, false);
    rewrite_project(&source, |name, text| match name {
        "3D/3dmodel.model" => {
            let second_object = {
                let start = text.find("<object id=\"3\"").unwrap();
                let close = "</object>";
                let end = text[start..].find(close).unwrap() + start + close.len();
                text[start..end].to_owned()
            };
            let third_object = second_object
                .replace("id=\"3\"", "id=\"6\"")
                .replace("objectid=\"5\"", "objectid=\"7\"")
                .replace("00000003-", "00000006-")
                .replace("00050000-", "00070000-");
            let second_item = text
                .lines()
                .find(|line| line.contains("<item ") && line.contains("objectid=\"3\""))
                .unwrap()
                .to_owned();
            let third_item = second_item
                .replace("objectid=\"3\"", "objectid=\"6\"")
                .replace("00000003-", "00000006-")
                .replace(TRANSLATION, "1 0 0 0 1 0 0 0 1 224 128 1");
            let second_item_now = second_item.replace(TRANSLATION, SECOND_TRANSLATION);
            text.replace(&second_object, &format!("{second_object}\n{third_object}"))
                .replace(&second_item, &format!("{second_item_now}\n{third_item}"))
        }
        "3D/Objects/3mf-export.stl_1.model" => {
            let start = text.find("<object id=\"5\"").unwrap();
            let close = "</object>";
            let end = text[start..].find(close).unwrap() + start + close.len();
            let fifth = text[start..end].to_owned();
            let seventh = fifth
                .replace("id=\"5\"", "id=\"7\"")
                .replace("00050000-", "00070000-");
            text.replace(&fifth, &format!("{fifth}\n{seventh}"))
        }
        SETTINGS => {
            let entry = "key=\"extruder\" value=\"1\"";
            assert_eq!(text.matches(entry).count(), 2, "extruder entries: {text}");
            let second_object = {
                let start = text.find("<object id=\"3\"").unwrap();
                let close = "</object>";
                let end = text[start..].find(close).unwrap() + start + close.len();
                text[start..end].to_owned()
            };
            let third_object = second_object
                .replace("<object id=\"3\"", "<object id=\"6\"")
                .replace("id=\"5\"", "id=\"7\"")
                .replace("second-cube.stl", "third-cube.stl");
            let template = {
                let start = text.find("<model_instance>").unwrap();
                let needle = "key=\"object_id\" value=\"3\"";
                let at = text[start..].find(needle).unwrap() + start;
                let begin = text[..at].rfind("<model_instance>").unwrap();
                let close = "</model_instance>";
                let end = text[at..].find(close).unwrap() + at + close.len();
                text[begin..end].to_owned()
            };
            let third_instance = template.replace(
                "key=\"object_id\" value=\"3\"",
                "key=\"object_id\" value=\"6\"",
            );
            let mut out = text
                .replace(&second_object, &format!("{second_object}\n{third_object}"))
                .replace(&template, &format!("{template}\n{third_instance}"));
            let mut rest = &out[..];
            let mut rebuilt = String::new();
            for slot in [1u32, 2, 3] {
                let at = rest.find(entry).unwrap();
                rebuilt.push_str(&rest[..at]);
                rebuilt.push_str(&format!("key=\"extruder\" value=\"{slot}\""));
                rest = &rest[at + entry.len()..];
            }
            rebuilt.push_str(rest);
            rebuilt
        }
        "Metadata/project_settings.config" => {
            let mut config: Value = serde_json::from_str(text).unwrap();
            config["print_sequence"] = json!("by object");
            serde_json::to_string(&config).unwrap()
        }
        _ => text.to_owned(),
    })
}
