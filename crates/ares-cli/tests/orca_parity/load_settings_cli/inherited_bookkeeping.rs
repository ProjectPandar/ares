//! Native `OrcaSlicer.cpp:2161–2203,3368–3380` compares the loaded process with its parent.

use std::{
    fs::{self, File},
    path::Path,
    process::Command,
};

use serde_json::{Value, json};
use zip::{ZipArchive, ZipWriter, write::SimpleFileOptions};

use super::banner_normalized;
use crate::{
    load_settings_3mf::load_settings_3mf_fixture,
    native_wall_clock::result_comparison_bytes,
    runner::{OrcaRunner, stages},
};

const LAYER_HEIGHT: &str = "0.21";
const HEADER: &str = "; different_settings_to_system = ";
const CURRENT_PARENT: &str = "Current Process";
const PREVIOUS_PARENT: &str = "Previous Process";

#[test]
fn mixed_case_user_from_matches_native() {
    compare_case(Case::UserFrom("FrOm"));
}

#[test]
fn lowercase_user_from_control_matches_native() {
    compare_case(Case::UserFrom("from"));
}

#[test]
fn colliding_user_from_matches_native() {
    compare_case(Case::UserFromCollision);
}

#[test]
fn repeated_user_parent_name_matches_native() {
    compare_case(Case::RepeatedParentName);
}

#[test]
fn repeated_user_source_marker_matches_native() {
    compare_case(Case::RepeatedChildMember("from", "system"));
}

#[test]
fn repeated_explicit_inherited_name_matches_native() {
    compare_case(Case::RepeatedChildMember("name", "Earlier child name"));
}

#[test]
fn user_process_inheriting_renamed_system_parent_matches_native() {
    compare_case(Case::VendorParent(PREVIOUS_PARENT));
}

#[test]
fn user_process_inheriting_current_system_parent_matches_native() {
    compare_case(Case::VendorParent(CURRENT_PARENT));
}

#[test]
fn inherited_process_matches_native_with_project_default() {
    compare_case(Case::Inherited);
}

#[test]
fn inherited_process_matches_native_with_project_value() {
    compare_case(Case::ProjectEqual);
}

#[test]
fn system_process_control_matches_native() {
    compare_case(Case::System);
}

#[test]
fn plain_project_control_matches_native() {
    compare_case(Case::Plain);
}

#[derive(Clone, Copy)]
enum Case {
    Inherited,
    ProjectEqual,
    UserFrom(&'static str),
    UserFromCollision,
    RepeatedParentName,
    RepeatedChildMember(&'static str, &'static str),
    VendorParent(&'static str),
    System,
    Plain,
}

impl Case {
    fn label(self) -> &'static str {
        match self {
            Self::Inherited => "inherited",
            Self::ProjectEqual => "inherited-project-equal",
            Self::UserFrom("FrOm") => "user-from-mixed-case",
            Self::UserFrom(_) => "user-from-lowercase",
            Self::UserFromCollision => "user-from-collision",
            Self::RepeatedParentName => "repeated-user-parent-name",
            Self::RepeatedChildMember("from", _) => "repeated-user-source-marker",
            Self::RepeatedChildMember(_, _) => "repeated-explicit-inherited-name",
            Self::VendorParent(PREVIOUS_PARENT) => "cli-renamed-vendor-parent",
            Self::VendorParent(_) => "cli-canonical-vendor-parent",
            Self::System => "system",
            Self::Plain => "plain",
        }
    }

    fn native_header(self) -> &'static str {
        match self {
            Self::Inherited
            | Self::ProjectEqual
            | Self::UserFrom(_)
            | Self::UserFromCollision
            | Self::RepeatedParentName
            | Self::RepeatedChildMember(_, _)
            | Self::VendorParent(_) => r#""layer_height;enable_prime_tower";;"#,
            Self::System => "enable_prime_tower;;",
            Self::Plain => ";;",
        }
    }
}

fn compare_case(case: Case) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = tempfile::Builder::new()
        .prefix(&format!("load-settings-{}-", case.label()))
        .tempdir_in(crate::artifacts::root_from_env().unwrap())
        .unwrap()
        .keep();
    let project = root.join("compatible-input.3mf");
    let input = load_settings_3mf_fixture("compatible-input.3mf");
    if matches!(case, Case::ProjectEqual) {
        set_project_height(&input, &project);
    } else {
        fs::copy(input, &project).unwrap();
    }
    let load_args = match case {
        Case::Plain => vec![],
        _ => load_args(&root, case),
    };
    let home = root.join("home");
    let tmp = root.join("tmp");
    for directory in [&home, &tmp] {
        fs::create_dir(directory).unwrap();
    }
    let appdir = crate::orca_job_appdir::job_appdir(root.join("native-appdir"));
    let envs = [
        ("HOME", home.to_str().unwrap()),
        ("XDG_CONFIG_HOME", home.to_str().unwrap()),
        ("XDG_CACHE_HOME", home.to_str().unwrap()),
        ("TMPDIR", tmp.to_str().unwrap()),
        ("ORCA_JOB_APPDIR", appdir.to_str().unwrap()),
        ("ORCA_250_JOB_APPDIR", appdir.to_str().unwrap()),
    ];

    let native_dir = root.join("native-output");
    fs::create_dir(&native_dir).unwrap();
    let native_args = [
        "--slice",
        "0",
        "--arrange",
        "0",
        "--outputdir",
        "native-output",
    ]
    .into_iter()
    .map(str::to_owned)
    .chain(load_args.iter().cloned())
    .chain([project.display().to_string()]);
    stages::run_exact_with_env(
        runner.bin(),
        native_args,
        &envs,
        stages::Stage::Slice,
        &root,
    )
    .unwrap_or_else(|error| panic!("Native failed; artifacts {root:?}: {error}"));
    let native_gcode = fs::read_to_string(native_dir.join("plate_1.gcode")).unwrap();
    assert_eq!(
        header(&native_gcode),
        Some(case.native_header()),
        "artifacts {root:?}"
    );
    if matches!(case, Case::VendorParent(_)) {
        let canonical_group = format!(r#"; inherits_group = "{CURRENT_PARENT}";;"#);
        assert!(
            native_gcode.lines().any(|line| line == canonical_group),
            "artifacts {root:?}"
        );
    }
    let native_result = fs::read(native_dir.join("result.json")).unwrap();
    let report: Value = serde_json::from_slice(&native_result).unwrap();
    assert_eq!(report["return_code"], 0, "artifacts {root:?}");
    let layer_height = if matches!(case, Case::Plain) {
        "0.2"
    } else {
        LAYER_HEIGHT
    };
    assert_eq!(
        report["layer_height"].as_f64().unwrap() as f32,
        layer_height.parse::<f32>().unwrap(),
        "artifacts {root:?}"
    );

    let ares_dir = root.join("ares-output");
    fs::create_dir(&ares_dir).unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_ares"))
        .current_dir(&root)
        .envs(envs)
        .arg("slice")
        .args(load_args)
        .args(["-o", "ares-output/plate_1.gcode"])
        .arg(&project)
        .output()
        .unwrap();
    fs::write(root.join("ares.stdout"), &output.stdout).unwrap();
    fs::write(root.join("ares.stderr"), &output.stderr).unwrap();
    assert!(
        output.status.success(),
        "Ares exited {}; artifacts {root:?}",
        output.status
    );
    let ares_result = fs::read(ares_dir.join("result.json")).unwrap();
    assert!(
        result_comparison_bytes(&ares_result) == result_comparison_bytes(&native_result),
        "result.json differs; artifacts {root:?}"
    );
    let ares_gcode = fs::read_to_string(ares_dir.join("plate_1.gcode")).unwrap();
    assert!(
        banner_normalized(ares_gcode.as_bytes()) == banner_normalized(native_gcode.as_bytes()),
        "whole G-code differs; different_settings_to_system: Native {:?}, Ares {:?}; artifacts {root:?}",
        header(&native_gcode),
        header(&ares_gcode)
    );
}

fn header(gcode: &str) -> Option<&str> {
    gcode.lines().find_map(|line| line.strip_prefix(HEADER))
}

fn load_args(root: &Path, case: Case) -> Vec<String> {
    fs::create_dir(root.join("system")).unwrap();
    let user = root.join("user/default");
    let machine_parent = user_parent("machine.json");
    let flat_machine_and_filament = matches!(
        case,
        Case::UserFrom(_)
            | Case::UserFromCollision
            | Case::RepeatedParentName
            | Case::RepeatedChildMember(_, _)
            | Case::VendorParent(_)
    );
    let mut machine = if flat_machine_and_filament {
        // Only the process child should trigger loading the user catalog.
        let mut machine = machine_parent;
        machine["from"] = "system".into();
        machine
    } else {
        let machine_name = machine_parent["name"].as_str().unwrap();
        write_json(
            &user.join(format!("machine/base/{machine_name}.json")),
            &machine_parent,
        );
        preset("user-machine.json")
    };
    let machine_path = user.join("machine/user-machine.json");
    machine["version"] = "2.5.0".into();
    write_json(&machine_path, &machine);

    let mut process = user_parent("process.json");
    if let Case::VendorParent(_) = case {
        let mut parent = process.clone();
        parent["from"] = "system".into();
        parent["instantiation"] = "true".into();
        parent["name"] = CURRENT_PARENT.into();
        parent["renamed_from"] = PREVIOUS_PARENT.into();
        write_json(&root.join("system/Acme/process/current.json"), &parent);
        write_json(
            &root.join("system/Acme.json"),
            &json!({
                "name": "Acme", "version": "02.05.00.00",
                "machine_model_list": [], "machine_list": [], "filament_list": [],
                "process_list": [{"name": CURRENT_PARENT, "sub_path": "process/current.json"}],
            }),
        );
    } else {
        let parent_path = user.join("process/base/root.json");
        write_json(&parent_path, &process);
        if matches!(case, Case::RepeatedParentName) {
            prepend_member(&parent_path, "name", "Earlier parent name");
        }
    }
    process["layer_height"] = LAYER_HEIGHT.into();
    match case {
        Case::System => process["from"] = "system".into(),
        Case::VendorParent(parent) => process["inherits"] = parent.into(),
        _ => process["inherits"] = "root".into(),
    }
    if let Case::UserFrom(key) = case {
        let value = process.as_object_mut().unwrap().remove("from").unwrap();
        process[key] = value;
    }
    if matches!(case, Case::UserFromCollision) {
        process["from"] = "system".into();
        process["FrOm"] = "user".into();
    }
    let process_path = user.join("process/child.json");
    write_json(&process_path, &process);
    if let Case::RepeatedChildMember(key, earlier) = case {
        prepend_member(&process_path, key, earlier);
    }

    let mut filament = user_parent("compatible-filament-0.json");
    if !flat_machine_and_filament {
        write_json(&user.join("filament/base/root.json"), &filament);
        filament["inherits"] = "root".into();
    }
    let filament_path = user.join("filament/child.json");
    write_json(&filament_path, &filament);

    vec![
        "--load-settings".to_owned(),
        format!("{};{}", machine_path.display(), process_path.display()),
        "--load-filaments".to_owned(),
        filament_path.display().to_string(),
        "--datadir".to_owned(),
        root.display().to_string(),
    ]
}

fn preset(name: &str) -> Value {
    serde_json::from_slice(&fs::read(load_settings_3mf_fixture(name)).unwrap()).unwrap()
}

fn user_parent(name: &str) -> Value {
    let mut parent = preset(name);
    parent["version"] = "2.5.0".into();
    parent["from"] = "user".into();
    parent.as_object_mut().unwrap().remove("inherits");
    parent
}

fn write_json(path: &Path, value: &Value) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, serde_json::to_vec_pretty(value).unwrap()).unwrap();
}

fn prepend_member(path: &Path, key: &str, earlier: &str) {
    let original = fs::read_to_string(path).unwrap();
    let body = original.strip_prefix('{').unwrap();
    fs::write(
        path,
        format!("{{\n  {}: {},{body}", json!(key), json!(earlier)),
    )
    .unwrap();
}

fn set_project_height(source: &Path, target: &Path) {
    const SETTINGS: &str = "Metadata/project_settings.config";
    let mut archive = ZipArchive::new(File::open(source).unwrap()).unwrap();
    let mut writer = ZipWriter::new(File::create(target).unwrap());
    let mut changed = false;
    for index in 0..archive.len() {
        let member = archive.by_index(index).unwrap();
        if member.name() == SETTINGS {
            let mut config: Value = serde_json::from_reader(member).unwrap();
            assert_eq!(config["layer_height"], "0.2");
            config["layer_height"] = LAYER_HEIGHT.into();
            writer
                .start_file(SETTINGS, SimpleFileOptions::default())
                .unwrap();
            serde_json::to_writer(&mut writer, &config).unwrap();
            changed = true;
        } else {
            writer.raw_copy_file(member).unwrap();
        }
    }
    assert!(changed, "missing {SETTINGS} in {source:?}");
    writer.finish().unwrap();
}
