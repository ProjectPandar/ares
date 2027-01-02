//! Native-first slicing with a staged Ender-3 vendor manifest.

use std::{
    fs,
    path::{Path, PathBuf},
};

use serde_json::{Map, Value, json};

use super::banner_normalized;
use crate::{
    native_wall_clock::result_comparison_bytes,
    runner::{OrcaRunner, placed_cube, repo_root, stages},
};

pub(super) const MACHINE: &str = "machine/Creality Ender-3 0.4 nozzle.json";
const PROCESS: &str = "process/0.20mm Standard @Creality Ender3 0.4.json";
pub(super) const FILAMENT: &str = "filament/Generic PLA @Creality.json";

pub(super) fn compare_process(
    label: &str,
    expected_height: &str,
    edit_leaf: impl FnOnce(&Path, &mut Map<String, Value>) -> Vec<Value>,
) {
    compare_process_with_manifest(label, expected_height, edit_leaf, |_| {});
}

pub(super) fn compare_process_with_manifest(
    label: &str,
    expected_height: &str,
    edit_leaf: impl FnOnce(&Path, &mut Map<String, Value>) -> Vec<Value>,
    edit_manifest: impl FnOnce(&Path),
) {
    compare_manifest(label, Some(expected_height), edit_leaf, edit_manifest);
}

pub(super) fn compare_invalid_manifest(
    label: &str,
    edit_leaf: impl FnOnce(&Path, &mut Map<String, Value>) -> Vec<Value>,
    edit_manifest: impl FnOnce(&Path),
) {
    compare_manifest(label, None, edit_leaf, edit_manifest);
}

fn compare_manifest(
    label: &str,
    expected_height: Option<&str>,
    edit_leaf: impl FnOnce(&Path, &mut Map<String, Value>) -> Vec<Value>,
    edit_manifest: impl FnOnce(&Path),
) {
    compare_selection(label, expected_height, |datadir| {
        stage_presets(datadir, edit_leaf);
        edit_manifest(&datadir.join("system/Creality.json"));
        datadir.join("system/Creality").join(FILAMENT)
    });
}

pub(super) fn compare_vendor_admission(
    label: &str,
    admitted: bool,
    edit_selection: impl FnOnce(&Path) -> PathBuf,
) {
    compare_selection(label, admitted.then_some("0.21"), |datadir| {
        stage_presets(datadir, |_, process| {
            process.insert("layer_height".into(), "0.21".into());
            Vec::new()
        });
        edit_selection(datadir)
    });
}

fn compare_selection(
    label: &str,
    expected_height: Option<&str>,
    stage: impl FnOnce(&Path) -> PathBuf,
) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = tempfile::Builder::new()
        .prefix(&format!("{label}-"))
        .tempdir_in(crate::artifacts::root_from_env().unwrap())
        .unwrap()
        .keep();
    let datadir = root.join("datadir");
    let filament = stage(&datadir);
    let vendor = datadir.join("system/Creality");
    let selection = [
        "--datadir".to_owned(),
        datadir.display().to_string(),
        "--load-settings".to_owned(),
        format!(
            "{};{}",
            vendor.join(MACHINE).display(),
            vendor.join(PROCESS).display()
        ),
        "--load-filaments".to_owned(),
        filament.display().to_string(),
    ];
    fs::write(
        root.join("cube10.stl"),
        placed_cube(&fs::read(repo_root().join("tests/parity/cube10.stl")).unwrap()),
    )
    .unwrap();
    for name in ["native-output", "ares-output", "home", "tmp"] {
        fs::create_dir(root.join(name)).unwrap();
    }
    let home = root.join("home");
    let tmp = root.join("tmp");
    let appdir = crate::orca_job_appdir::job_appdir(root.join("native-appdir"));
    let envs = [
        ("HOME", home.to_str().unwrap()),
        ("XDG_CONFIG_HOME", home.to_str().unwrap()),
        ("XDG_CACHE_HOME", home.to_str().unwrap()),
        ("TMPDIR", tmp.to_str().unwrap()),
        ("ORCA_JOB_APPDIR", appdir.to_str().unwrap()),
        ("ORCA_250_JOB_APPDIR", appdir.to_str().unwrap()),
    ];
    let native_status = stages::run_exact_with_env(
        runner.bin(),
        [
            "--slice",
            "0",
            "--arrange",
            "0",
            "--outputdir",
            "native-output",
        ]
        .into_iter()
        .map(str::to_owned)
        .chain(selection.iter().cloned())
        .chain(["cube10.stl".to_owned()]),
        &envs,
        stages::Stage::Slice,
        &root,
    );
    let expected_exit = if expected_height.is_some() { 0 } else { 251 };
    let native_exit = match native_status {
        Ok(()) => 0,
        Err(error) => {
            let captured = error
                .captured
                .as_ref()
                .unwrap_or_else(|| panic!("Native failed {label}; artifacts {root:?}: {error}"));
            fs::write(root.join("native.stderr"), &captured.stderr).unwrap();
            captured
                .code
                .unwrap_or_else(|| panic!("Native failed {label}; artifacts {root:?}: {error}"))
        }
    };
    fs::write(root.join("native.exit"), native_exit.to_string()).unwrap();
    assert_eq!(
        native_exit, expected_exit,
        "Native {label}; artifacts {root:?}"
    );
    let native_gcode = root.join("native-output/plate_1.gcode");
    let native_result = fs::read(root.join("native-output/result.json")).unwrap();
    let report: Value = serde_json::from_slice(&native_result).unwrap();
    assert_eq!(
        report["return_code"],
        if expected_exit == 0 { 0 } else { -5 },
        "artifacts {root:?}"
    );
    let native = expected_height.map(|height| {
        let gcode = fs::read_to_string(&native_gcode).unwrap();
        assert_eq!(layer_height(&gcode), Some(height), "artifacts {root:?}");
        gcode
    });
    if native.is_none() {
        assert!(!native_gcode.exists(), "artifacts {root:?}");
    }

    let output = std::process::Command::new(env!("CARGO_BIN_EXE_ares"))
        .current_dir(&root)
        .envs(envs)
        .arg("slice")
        .args(selection)
        .args(["-o", "ares-output/plate_1.gcode", "cube10.stl"])
        .output()
        .unwrap();
    fs::write(root.join("ares.stdout"), &output.stdout).unwrap();
    fs::write(root.join("ares.stderr"), &output.stderr).unwrap();
    let ares_exit = output.status.code().expect("Ares process was terminated");
    fs::write(root.join("ares.exit"), ares_exit.to_string()).unwrap();
    assert_eq!(ares_exit, expected_exit, "Ares {label}; artifacts {root:?}");
    let ares_gcode = root.join("ares-output/plate_1.gcode");
    let ares_result = fs::read(root.join("ares-output/result.json")).unwrap();
    let Some(native) = native else {
        assert!(!ares_gcode.exists(), "artifacts {root:?}");
        assert_eq!(
            result_comparison_bytes(&ares_result),
            result_comparison_bytes(&native_result),
            "artifacts {root:?}"
        );
        return;
    };
    let ares = fs::read_to_string(ares_gcode).unwrap();
    let gcode_matches = banner_normalized(ares.as_bytes()) == banner_normalized(native.as_bytes());
    let report_matches =
        result_comparison_bytes(&ares_result) == result_comparison_bytes(&native_result);
    assert!(
        gcode_matches && report_matches,
        "{label}: G-code match={gcode_matches}, result.json match={report_matches}; layer_height Native {:?}, Ares {:?}; artifacts {root:?}",
        layer_height(&native),
        layer_height(&ares),
    );
}

fn stage_presets(
    datadir: &Path,
    edit_leaf: impl FnOnce(&Path, &mut Map<String, Value>) -> Vec<Value>,
) {
    let profiles = repo_root().join("OrcaSlicer/resources/profiles");
    let system = datadir.join("system");
    fs::create_dir_all(&system).unwrap();
    for vendor in ["Creality", "OrcaFilamentLibrary"] {
        let manifest = format!("{vendor}.json");
        fs::copy(profiles.join(&manifest), system.join(&manifest)).unwrap();
        copy_tree(&profiles.join(vendor), &system.join(vendor));
    }
    let vendor = system.join("Creality");
    for entry in [MACHINE, PROCESS, FILAMENT] {
        let path = vendor.join(entry);
        let mut preset = read_json(&path);
        assert_eq!(preset["from"], "system");
        preset["version"] = json!("2.5.0");
        preset
            .as_object_mut()
            .unwrap()
            .entry("instantiation")
            .or_insert(json!("true"));
        write_json(&path, &preset);
    }
    let process_path = vendor.join(PROCESS);
    let mut process = read_json(&process_path);
    let fields = process.as_object_mut().unwrap();
    assert!(
        fields["inherits"]
            .as_str()
            .is_some_and(|parent| !parent.is_empty())
    );
    assert!(!fields.contains_key("include") && !fields.contains_key("InClUdE"));
    fields.remove("layer_height");
    let templates = edit_leaf(&vendor, fields);
    write_json(&process_path, &process);

    let path = system.join("Creality.json");
    let mut manifest = read_json(&path);
    let rows = manifest["process_list"].as_array_mut().unwrap();
    let position = rows
        .iter()
        .position(|row| row["sub_path"] == PROCESS)
        .unwrap();
    rows.splice(position..position, templates);
    write_json(&path, &manifest);
}

pub(super) fn stage_height_template(vendor: &Path, name: &str) -> Value {
    stage_instantiation_template(vendor, name, "instantiation")
}

pub(super) fn stage_instantiation_template(vendor: &Path, name: &str, key: &str) -> Value {
    let path = format!("process/{name}.json");
    let mut template = json!({
        "type": "process", "name": name, "from": "system", "version": "2.5.0",
        "instantiation": "false", "layer_height": "0.21",
    });
    if key != "instantiation" {
        let value = template
            .as_object_mut()
            .unwrap()
            .remove("instantiation")
            .unwrap();
        template[key] = value;
    }
    write_json(&vendor.join(&path), &template);
    json!({"name": name, "sub_path": path})
}

pub(super) fn stage_from_template(vendor: &Path, name: &str, key: &str) -> Value {
    let path = format!("process/{name}.json");
    let mut template = json!({
        "type": "process", "name": name, "from": "system", "version": "2.5.0",
        "instantiation": "false", "layer_height": "0.21",
    });
    if key != "from" {
        let value = template.as_object_mut().unwrap().remove("from").unwrap();
        template[key] = value;
    }
    write_json(&vendor.join(&path), &template);
    json!({"name": name, "sub_path": path})
}

fn layer_height(gcode: &str) -> Option<&str> {
    gcode
        .lines()
        .find_map(|line| line.strip_prefix("; layer_height = "))
}

pub(super) fn read_json(path: &Path) -> Value {
    serde_json::from_slice(&fs::read(path).unwrap()).unwrap()
}

pub(super) fn write_json(path: &Path, value: &Value) {
    fs::write(path, serde_json::to_vec_pretty(value).unwrap()).unwrap();
}

fn copy_tree(source: &Path, target: &Path) {
    fs::create_dir(target).unwrap();
    for entry in fs::read_dir(source).unwrap() {
        let entry = entry.unwrap();
        let target = target.join(entry.file_name());
        if entry.file_type().unwrap().is_dir() {
            copy_tree(&entry.path(), &target);
        } else {
            fs::copy(entry.path(), target).unwrap();
        }
    }
}
