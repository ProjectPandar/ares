#![cfg(target_os = "linux")]
//! `OrcaSlicer.cpp:2109-2152`, `2205-2260`, `2280-2374`, `PresetBundle.cpp:618-722`:
//! CLI preset argument and admission boundaries.

use std::{ffi::OsString, fs, path::PathBuf};

use serde_json::{Value, json};

use crate::{
    OrcaRunner, artifacts,
    case_support::{
        cli_compatible_expression_group::stage_installed_cli,
        cli_no_check::{gcode, inventory, run},
    },
    native_wall_clock::result_comparison_bytes,
    runner::repo_root,
};

const STL: &str = "tests/parity/cube10.stl";
const SAVED: &str = "tests/parity/orca_cli_ender3.3mf";
const PROCESS_PARENT: &str = "0.20mm Standard @Creality Ender3 0.4";

struct Case {
    root: PathBuf,
    data: PathBuf,
}

impl Case {
    fn new(label: &str) -> Self {
        let root = tempfile::Builder::new()
            .prefix(&format!("preset-admission-{label}-"))
            .tempdir_in(artifacts::root_from_env().unwrap())
            .unwrap()
            .keep();
        let data = root.join("data");
        let system = data.join("system");
        fs::create_dir_all(&system).unwrap();
        let profiles = repo_root().join("OrcaSlicer/resources/profiles");
        for vendor in ["Creality", "OrcaFilamentLibrary"] {
            for name in [vendor.to_string(), format!("{vendor}.json")] {
                std::os::unix::fs::symlink(profiles.join(&name), system.join(&name)).unwrap();
            }
        }
        Self { root, data }
    }

    fn write(&self, path: &str, value: Value) -> PathBuf {
        let file = self.root.join(path);
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        fs::write(&file, value.to_string()).unwrap();
        file
    }

    fn compare(&self, args: &[OsString], model: &str, success: bool) {
        let Some(runner) = OrcaRunner::from_env().unwrap() else {
            return;
        };
        let mut argv = vec!["--datadir".into(), self.data.clone().into()];
        argv.extend(args.iter().cloned());
        argv.extend([
            "--outputdir".into(),
            "out".into(),
            repo_root().join(model).into(),
        ]);
        let root = &self.root;
        fs::write(root.join("argv"), format!("{argv:?}\n")).unwrap();
        let native = run(runner.bin(), root, "native", &argv);
        let stderr = String::from_utf8_lossy(&native.stderr);
        assert_eq!(
            native.status.code(),
            Some(if success { 0 } else { 251 }),
            "{root:?}: {stderr}"
        );
        let ares = run(&stage_installed_cli(root), root, "ares", &argv);
        assert_eq!(ares, native, "{root:?}");
        let observe = |engine: &str| {
            let cwd = root.join(engine).join("cwd");
            let report = fs::read(cwd.join("out/result.json")).unwrap_or_default();
            let mut files = inventory(&cwd);
            files.retain(|name| name != "00000.log");
            (files, result_comparison_bytes(&report))
        };
        assert_eq!(observe("ares"), observe("native"), "{root:?}");
        if success {
            let read = |engine: &str| gcode(&root.join(engine).join("cwd"));
            assert!(read("ares") == read("native"), "G-code differs: {root:?}");
        }
    }

    fn native_stderr(&self) -> String {
        fs::read_to_string(self.root.join("native/stderr")).unwrap()
    }
}

fn load_settings(path: &std::path::Path) -> Vec<OsString> {
    vec!["--load-settings".into(), path.into()]
}

fn slice_args(path: &std::path::Path) -> Vec<OsString> {
    let mut args = load_settings(path);
    args.extend(["--slice".into(), "0".into()]);
    args
}

#[test]
fn datadir_stl_with_only_one_preset_option_matches_native() {
    for typed in [false, true] {
        let case = Case::new(if typed { "stl-typed" } else { "stl-untyped" });
        let mut preset = json!({
            "from": "User",
            "name": "My process",
            "inherits": PROCESS_PARENT,
            "version": "2.5.0.0",
            "print_settings_id": "My process",
            "wall_loops": "5"
        });
        if typed {
            preset["type"] = json!("process");
        }
        let loose = case.write("loose-process.json", preset);
        case.compare(&slice_args(&loose), STL, false);
        let stderr = case.native_stderr();
        assert!(
            stderr.contains(if typed {
                "Preset was not found in the loaded bundle"
            } else {
                "Preset type could not be resolved"
            }),
            "{stderr}"
        );
    }
}

#[test]
fn filament_file_in_load_settings_slices_the_saved_project() {
    for typed in [false, true] {
        let case = Case::new(if typed {
            "filament-typed"
        } else {
            "filament-untyped"
        });
        let mut preset = json!({
            "from": "User",
            "name": "My A",
            "inherits": "Generic PLA @Creality",
            "version": "2.5.0.0",
            "filament_settings_id": ["My A"],
            "filament_id": "Pxyz",
            "filament_flow_ratio": ["0.9"]
        });
        if typed {
            preset["type"] = json!("filament");
        }
        let path = case.root.join("data/user/default/filament/My A.json");
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, preset.to_string()).unwrap();
        case.compare(&slice_args(&path), SAVED, true);
    }
}

#[test]
fn explicit_bad_type_or_from_fails_as_a_preset_file() {
    for (label, file, reason) in [
        (
            "empty-type",
            json!({"from": "User", "name": "My process", "inherits": PROCESS_PARENT, "version": "2.5.0.0", "type": "", "wall_loops": "5"}),
            "Unsupported preset type: ",
        ),
        (
            "unknown-type",
            json!({"from": "User", "name": "My process", "inherits": PROCESS_PARENT, "version": "2.5.0.0", "type": "bogus", "wall_loops": "5"}),
            "Unsupported preset type: bogus",
        ),
        (
            "bad-from",
            json!({"from": "bogus", "name": "My process", "inherits": PROCESS_PARENT, "version": "2.5.0.0", "wall_loops": "5"}),
            "'s from bogus unsupported",
        ),
    ] {
        let case = Case::new(label);
        let path = case.write("bad.json", file);
        case.compare(&slice_args(&path), SAVED, false);
        let stderr = case.native_stderr();
        assert!(stderr.contains(reason), "{stderr}");
    }
}

#[test]
fn broken_vendor_manifest_beside_a_system_file_reports_the_type_probe() {
    let case = Case::new("broken-manifest");
    let manifest = case.data.join("system/Broken.json");
    fs::write(&manifest, "{ broken").unwrap();
    let preset = case.data.join("system/Broken/process/p.json");
    fs::create_dir_all(preset.parent().unwrap()).unwrap();
    fs::write(
        &preset,
        json!({"from": "system", "name": "P", "version": "2.5.0.0", "wall_loops": "3"}).to_string(),
    )
    .unwrap();
    case.compare(&slice_args(&preset), SAVED, false);
    assert!(
        case.native_stderr()
            .contains("Preset type could not be resolved")
    );
}

#[path = "cli_preset_admission/mixed_bundles.rs"]
mod mixed_bundles;
#[path = "cli_preset_admission/preset_json_reader.rs"]
mod preset_json_reader;

#[path = "cli_preset_admission/preset_nil_values.rs"]
mod preset_nil_values;
#[path = "cli_preset_admission/user_directory_hygiene.rs"]
mod user_directory_hygiene;
#[path = "cli_preset_admission/user_instantiation_false.rs"]
mod user_instantiation_false;
