#![cfg(target_os = "linux")]
//! Loaded-filament variant overlay: shifted slots, destination-first padding,
//! and missing keys mapped by variant name (`OrcaSlicer.cpp:3580-3805`).
use std::{
    ffi::OsString,
    fs,
    io::{Read, Write},
    path::Path,
};

use serde_json::{Map, Value, json};

use crate::{
    artifacts,
    case_support::cli_run,
    runner::{OrcaRunner, repo_root},
};

const BASE: &str = "tests/parity/mixed-filament-runtime/grid-3-whole.3mf";

fn root(case: &str) -> tempfile::TempDir {
    tempfile::Builder::new()
        .prefix(&format!("filament-overlay-{case}-"))
        .tempdir_in(artifacts::root_from_env().unwrap())
        .unwrap()
}

fn strings(args: &[&str]) -> Vec<OsString> {
    args.iter().map(OsString::from).collect()
}

fn filament(name: &str, variants: &[&str], keys: Value) -> Value {
    let mut object = match keys {
        Value::Object(object) => object,
        _ => Map::new(),
    };
    object.insert("type".into(), json!("filament"));
    object.insert("name".into(), json!(name));
    object.insert("from".into(), json!("system"));
    object.insert("filament_id".into(), json!("SYN1"));
    object.insert("filament_diameter".into(), json!(["1.75"]));
    object.insert("filament_extruder_variant".into(), json!(variants));
    Value::Object(object)
}

fn write_project(path: &Path, edit: impl FnOnce(&mut Map<String, Value>)) {
    let mut archive =
        zip::ZipArchive::new(fs::File::open(repo_root().join(BASE)).unwrap()).unwrap();
    let mut saved: Map<String, Value> = {
        let mut file = archive.by_name("Metadata/project_settings.config").unwrap();
        let mut text = String::new();
        file.read_to_string(&mut text).unwrap();
        serde_json::from_str(&text).unwrap()
    };
    edit(&mut saved);
    let mut output = zip::ZipWriter::new(fs::File::create(path).unwrap());
    for index in 0..archive.len() {
        let mut file = archive.by_index(index).unwrap();
        output
            .start_file(file.name(), zip::write::SimpleFileOptions::default())
            .unwrap();
        if file.name() == "Metadata/project_settings.config" {
            output
                .write_all(&serde_json::to_vec(&saved).unwrap())
                .unwrap();
        } else {
            let mut bytes = Vec::new();
            file.read_to_end(&mut bytes).unwrap();
            output.write_all(&bytes).unwrap();
        }
    }
    output.finish().unwrap();
}

fn base_saved(saved: &mut Map<String, Value>, names: [&str; 3], variants: usize) {
    saved.insert("filament_settings_id".into(), json!(names));
    saved.insert(
        "inherits_group".into(),
        json!([names[0], names[1], names[2], "", ""]),
    );
    saved.insert(
        "different_settings_to_system".into(),
        json!(["", "", "", "", ""]),
    );
    saved.insert("filament_ids".into(), json!(["GFA00", "GFA01", "GFA00"]));
    for key in [
        "filament_retract_after_wipe",
        "filament_retract_length_nc",
        "filament_retract_length_toolchange",
        "filament_retract_lift_above",
        "filament_retract_lift_below",
        "filament_retract_lift_enforce",
        "filament_retract_restart_extra_toolchange",
    ] {
        saved.insert(key.into(), json!(vec!["nil"; variants]));
    }
}

fn compare_json(root: &Path, project: &Path, files: &[(&str, Value)], list: String) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let mut paths = Vec::new();
    for (name, value) in files {
        let path = root.join(name);
        fs::write(&path, serde_json::to_vec(value).unwrap()).unwrap();
        paths.push(path.to_string_lossy().into_owned());
    }
    let load = if list.contains("{0}") {
        paths.iter().enumerate().fold(list, |text, (index, path)| {
            text.replace(&format!("{{{index}}}"), path)
        })
    } else {
        list.replace("FILES", &paths.join(";"))
    };
    let argv = strings(&[
        "--debug",
        "0",
        "--load-filaments",
        &load,
        "--export-settings",
        "out.json",
        project.to_str().unwrap(),
    ]);
    let native = cli_run(runner.bin(), root, "native", &argv);
    let ares = cli_run(Path::new(env!("CARGO_BIN_EXE_ares")), root, "ares", &argv);
    assert_eq!(native.status.code(), Some(0), "native: {:?}", native.stderr);
    assert_eq!(ares.status.code(), Some(0), "ares: {:?}", ares.stderr);
    let native: Value =
        serde_json::from_slice(&fs::read(root.join("native/cwd/out.json")).unwrap()).unwrap();
    let ares: Value =
        serde_json::from_slice(&fs::read(root.join("ares/cwd/out.json")).unwrap()).unwrap();
    assert_eq!(ares, native, "whole exported JSON differs: {root:?}");
}

#[test]
fn shifted_variant_slots_follow_earlier_growth() {
    let Some(_) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = root("shifted");
    let project = root.path().join("project.3mf");
    write_project(&project, |saved| {
        base_saved(saved, ["Bambu PLA Basic @BBL X1C"; 3], 3);
        saved.insert(
            "filament_extruder_variant".into(),
            json!([
                "Direct Drive Standard",
                "Direct Drive Standard",
                "Direct Drive Standard"
            ]),
        );
        saved.insert("filament_self_index".into(), json!(["1", "2", "3"]));
        saved.insert("fan_max_speed".into(), json!(["10", "20", "30"]));
        saved.insert("nozzle_temperature".into(), json!(["210", "220", "230"]));
    });
    let case = root.path().join("case");
    fs::create_dir(&case).unwrap();
    compare_json(
        &case,
        &project,
        &[
            (
                "first.json",
                filament(
                    "SynA",
                    &["Direct Drive Standard", "Direct Drive High Flow"],
                    json!({"fan_max_speed": ["11", "12"], "nozzle_temperature": ["211", "212"]}),
                ),
            ),
            (
                "second.json",
                filament(
                    "SynB",
                    &["Direct Drive Standard"],
                    json!({"fan_max_speed": ["21"], "nozzle_temperature": ["221"]}),
                ),
            ),
        ],
        "FILES".into(),
    );
}

#[test]
fn destination_first_value_pads_missing_variants() {
    let Some(_) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = root("padding");
    let project = root.path().join("project.3mf");
    write_project(&project, |saved| {
        base_saved(saved, ["Custom 1", "Custom 2", "Custom 3"], 3);
        saved.insert(
            "filament_extruder_variant".into(),
            json!([
                "Direct Drive Standard",
                "Direct Drive Standard",
                "Direct Drive Standard"
            ]),
        );
        saved.insert("filament_self_index".into(), json!(["1", "2", "3"]));
        saved.insert("fan_max_speed".into(), json!(["5"]));
        saved.insert("nozzle_temperature".into(), json!(["210", "220", "230"]));
    });
    let case = root.path().join("case");
    fs::create_dir(&case).unwrap();
    compare_json(
        &case,
        &project,
        &[(
            "third.json",
            filament(
                "SynC",
                &["Direct Drive Standard"],
                json!({"fan_max_speed": ["7"], "nozzle_temperature": ["231"]}),
            ),
        )],
        ";;FILES".into(),
    );
}

#[test]
fn missing_variant_key_matches_variant_names() {
    let Some(_) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = root("missing-key");
    let project = root.path().join("project.3mf");
    write_project(&project, |saved| {
        base_saved(saved, ["Custom 1", "Custom 2", "Custom 3"], 4);
        saved.insert(
            "filament_extruder_variant".into(),
            json!([
                "Direct Drive Standard",
                "Direct Drive Standard",
                "Direct Drive Standard",
                "Direct Drive High Flow"
            ]),
        );
        saved.insert("filament_self_index".into(), json!(["1", "2", "3", "3"]));
        saved.insert("fan_max_speed".into(), json!(["10", "20", "30", "40"]));
        saved.insert(
            "nozzle_temperature".into(),
            json!(["210", "220", "230", "240"]),
        );
    });
    let case = root.path().join("case");
    fs::create_dir(&case).unwrap();
    compare_json(
        &case,
        &project,
        &[(
            "third.json",
            filament(
                "SynD",
                &[
                    "Direct Drive High Flow",
                    "Direct Drive Standard",
                    "Direct Drive E3D High Flow",
                ],
                json!({"nozzle_temperature": ["241", "242", "243"]}),
            ),
        )],
        ";;FILES".into(),
    );
}

#[test]
fn destination_first_value_pads_when_earlier_slots_are_loaded() {
    let Some(_) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = root("padding-forward");
    let project = root.path().join("project.3mf");
    write_project(&project, |saved| {
        base_saved(saved, ["Custom 1", "Custom 2", "Custom 3"], 3);
        saved.insert(
            "filament_extruder_variant".into(),
            json!([
                "Direct Drive Standard",
                "Direct Drive Standard",
                "Direct Drive Standard"
            ]),
        );
        saved.insert("filament_self_index".into(), json!(["1", "2", "3"]));
        saved.insert("fan_max_speed".into(), json!(["5"]));
        saved.insert("nozzle_temperature".into(), json!(["210", "220", "230"]));
    });
    let case = root.path().join("case");
    fs::create_dir(&case).unwrap();
    compare_json(
        &case,
        &project,
        &[
            (
                "first.json",
                filament(
                    "SynA",
                    &["Direct Drive Standard"],
                    json!({"fan_max_speed": ["7"], "nozzle_temperature": ["211"]}),
                ),
            ),
            (
                "second.json",
                filament(
                    "SynB",
                    &["Direct Drive Standard"],
                    json!({"fan_max_speed": ["8"], "nozzle_temperature": ["212"]}),
                ),
            ),
        ],
        "FILES".into(),
    );
}

#[test]
fn absent_variant_key_counts_as_one_variant() {
    let Some(_) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = root("absent-variant-key");
    let project = root.path().join("project.3mf");
    write_project(&project, |saved| {
        base_saved(saved, ["Custom 1", "Custom 2", "Custom 3"], 4);
        saved.insert(
            "filament_extruder_variant".into(),
            json!([
                "Direct Drive Standard",
                "Direct Drive Standard",
                "Direct Drive Standard",
                "Direct Drive High Flow"
            ]),
        );
        saved.insert("filament_self_index".into(), json!(["1", "2", "3", "3"]));
        saved.insert("fan_max_speed".into(), json!(["10", "20", "30", "40"]));
        saved.insert(
            "nozzle_temperature".into(),
            json!(["210", "220", "230", "240"]),
        );
    });
    let case = root.path().join("case");
    fs::create_dir(&case).unwrap();
    let mut file = filament(
        "SynE",
        &[],
        json!({"fan_max_speed": ["7"], "nozzle_temperature": ["231"]}),
    );
    file.as_object_mut()
        .unwrap()
        .remove("filament_extruder_variant");
    compare_json(&case, &project, &[("third.json", file)], ";;FILES".into());
}

#[path = "variant_list_padding.rs"]
mod variant_list_padding;
