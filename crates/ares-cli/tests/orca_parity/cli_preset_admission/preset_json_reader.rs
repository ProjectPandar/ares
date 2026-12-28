//! `Config.cpp:672-709`, `Config.hpp:2016-2043`, `Preset.cpp:1883-1898`:
//! user preset substitutions and preset JSON reader rules.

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

pub(super) const STL: &str = "tests/parity/cube10.stl";
pub(super) const MACHINE: &str = "system/BBL/machine/Bambu Lab X1 Carbon 0.4 nozzle.json";
pub(super) const PROCESS: &str = "system/BBL/process/0.20mm Standard @BBL X1C.json";
pub(super) const FILAMENT: &str = "system/BBL/filament/Bambu PLA Basic @BBL X1C.json";
pub(super) const PROCESS_PARENT: &str = "0.20mm Standard @BBL X1C";
pub(super) const FILAMENT_PARENT: &str = "Bambu PLA Basic @BBL X1C";
const MACHINE_PARENT: &str = "Bambu Lab X1 Carbon 0.4 nozzle";

fn join_list(paths: &[PathBuf]) -> OsString {
    let mut joined = OsString::new();
    for (index, path) in paths.iter().enumerate() {
        if index > 0 {
            joined.push(";");
        }
        joined.push(path);
    }
    joined
}

pub(super) struct PresetCase {
    root: PathBuf,
    data: PathBuf,
}

impl PresetCase {
    pub(super) fn new(label: &str) -> Self {
        let root = tempfile::Builder::new()
            .prefix(&format!("preset-json-{label}-"))
            .tempdir_in(artifacts::root_from_env().unwrap())
            .unwrap()
            .keep();
        let data = root.join("data");
        let system = data.join("system");
        fs::create_dir_all(&system).unwrap();
        let profiles = repo_root().join("OrcaSlicer/resources/profiles");
        for vendor in ["BBL", "OrcaFilamentLibrary"] {
            for name in [vendor.to_string(), format!("{vendor}.json")] {
                std::os::unix::fs::symlink(profiles.join(&name), system.join(&name)).unwrap();
            }
        }
        Self { root, data }
    }

    pub(super) fn write_raw(&self, rel: &str, bytes: &[u8]) -> PathBuf {
        let file = self.data.join("user/default").join(rel);
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        fs::write(&file, bytes).unwrap();
        file
    }

    pub(super) fn write_user(&self, rel: &str, mut value: Value) -> PathBuf {
        let file = self.data.join("user/default").join(rel);
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        value["from"] = "User".into();
        value["version"] = "2.5.0.0".into();
        value["name"] = file.file_stem().unwrap().to_str().unwrap().into();
        fs::write(&file, value.to_string()).unwrap();
        file
    }

    pub(super) fn system(&self, rel: &str) -> PathBuf {
        self.data.join(rel)
    }

    pub(super) fn compare(&self, settings: &[PathBuf], filaments: &[PathBuf], success: bool) {
        let Some(runner) = OrcaRunner::from_env().unwrap() else {
            return;
        };
        let argv: Vec<OsString> = vec![
            "--datadir".into(),
            self.data.clone().into(),
            "--load-settings".into(),
            join_list(settings),
            "--load-filaments".into(),
            join_list(filaments),
            "--slice".into(),
            "0".into(),
            "--outputdir".into(),
            "out".into(),
            repo_root().join(STL).into(),
        ];
        let root = &self.root;
        let native = run(runner.bin(), root, "native", &argv);
        assert_eq!(
            native.status.code(),
            Some(if success { 0 } else { 251 }),
            "{root:?}: {}",
            String::from_utf8_lossy(&native.stderr)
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
            assert!(gcode(&root.join("ares/cwd")) == gcode(&root.join("native/cwd")));
        }
    }
}

#[test]
fn preset_reader_json_rules_match_native() {
    let valid = json!({
        "type": "process",
        "from": "User",
        "version": "2.5.0.0",
        "name": "Odd",
        "inherits": PROCESS_PARENT,
        "instantiation": "true",
        "wall_loops": "4"
    });
    let mut bom = b"\xef\xbb\xbf".to_vec();
    bom.extend_from_slice(valid.to_string().as_bytes());
    let mut trailing = valid.to_string().into_bytes();
    trailing.extend_from_slice(b" garbage");
    let value = |fields: Value| {
        let mut object = json!({
            "type": "process",
            "from": "User",
            "version": "2.5.0.0",
            "name": "Odd",
            "inherits": PROCESS_PARENT,
            "instantiation": "true"
        });
        object
            .as_object_mut()
            .unwrap()
            .extend(fields.as_object().unwrap().clone());
        object.to_string().into_bytes()
    };
    let cases: [(&str, Vec<u8>, bool); 8] = [
        ("bom", bom, true),
        ("trailing", trailing, true),
        ("number-value", value(json!({"wall_loops": 4})), true),
        ("bool-value", value(json!({"enable_support": true})), true),
        (
            "object-value",
            value(json!({"wall_loops": {"a": "4"}})),
            true,
        ),
        ("null-value", value(json!({"wall_loops": null})), true),
        (
            "invalid-array-before-type",
            value(json!({
                "layer_height": "0.3",
                "outer_wall_speed": [60],
                "wall_loops": "4"
            })),
            false,
        ),
        (
            "invalid-array-stops-later-keys",
            value(json!({
                "layer_height": "0.3",
                "wall_loops": [60],
                "wipe_tower_extra_spacing": "5"
            })),
            true,
        ),
    ];
    for (label, bytes, success) in cases {
        let direct = PresetCase::new(&format!("direct-{label}"));
        let odd = direct.write_raw("process/Odd.json", &bytes);
        let machine = direct.system(MACHINE);
        let filament = direct.system(FILAMENT);
        direct.compare(&[machine, odd], &[filament], success);

        let parent = PresetCase::new(&format!("parent-{label}"));
        parent.write_raw("process/base/Odd.json", &bytes);
        let main = parent.write_user(
            "process/Main.json",
            json!({
                "type": "process",
                "inherits": "Odd",
                "instantiation": "true",
                "sparse_infill_density": "31%"
            }),
        );
        let machine = parent.system(MACHINE);
        let filament = parent.system(FILAMENT);
        parent.compare(&[machine, main], &[filament], success);
    }
}

#[test]
fn preset_reader_messages_match_native() {
    for (label, bytes) in [("array", b"[]".as_slice()), ("null", b"null".as_slice())] {
        let case = PresetCase::new(&format!("root-{label}"));
        let odd = case.write_raw("process/Odd.json", bytes);
        let machine = case.system(MACHINE);
        let filament = case.system(FILAMENT);
        case.compare(&[machine, odd], &[filament], false);
    }

    let case = PresetCase::new("filament-type-process");
    let filament = case.write_user(
        "filament/OddF.json",
        json!({
            "type": "process",
            "inherits": FILAMENT_PARENT,
            "instantiation": "true",
            "nozzle_temperature": ["211"]
        }),
    );
    let machine = case.system(MACHINE);
    let process = case.system(PROCESS);
    case.compare(&[machine, process], &[filament], false);
}

#[test]
fn invalid_bool_and_enum_values_are_substituted_like_native() {
    let cases = [
        (
            "process-scalar-bool",
            "process",
            "UserProcBool.json",
            PROCESS_PARENT,
            json!({"enable_support": "maybe"}),
        ),
        (
            "process-vector-bool",
            "process",
            "UserProcBoolVec.json",
            PROCESS_PARENT,
            json!({"enable_overhang_bridge_fan": ["maybe"]}),
        ),
        (
            "process-enum",
            "process",
            "UserProcEnum.json",
            PROCESS_PARENT,
            json!({"sparse_infill_pattern": "nope"}),
        ),
        (
            "filament-scalar-bool",
            "filament",
            "UserFilBool.json",
            FILAMENT_PARENT,
            json!({"filament_soluble": "maybe"}),
        ),
        (
            "filament-vector-bool",
            "filament",
            "UserFilBoolVec.json",
            FILAMENT_PARENT,
            json!({"filament_soluble": ["maybe"]}),
        ),
        (
            "filament-enum",
            "filament",
            "UserFilEnum.json",
            FILAMENT_PARENT,
            json!({"overhang_fan_threshold": ["bogus"]}),
        ),
        (
            "machine-scalar-bool",
            "machine",
            "UserMachBool.json",
            MACHINE_PARENT,
            json!({"use_firmware_retraction": "maybe"}),
        ),
        (
            "machine-vector-bool",
            "machine",
            "UserMachBoolVec.json",
            MACHINE_PARENT,
            json!({"retract_when_changing_layer": ["maybe"]}),
        ),
        (
            "machine-enum",
            "machine",
            "UserMachEnum.json",
            MACHINE_PARENT,
            json!({"printer_structure": "bogus"}),
        ),
    ];
    for (label, kind, name, parent, fields) in cases {
        let case = PresetCase::new(label);
        let mut value = json!({
            "type": kind,
            "inherits": parent,
            "instantiation": "true"
        });
        value
            .as_object_mut()
            .unwrap()
            .extend(fields.as_object().unwrap().clone());
        let user = case.write_user(&format!("{kind}/{name}"), value);
        let machine = case.system(MACHINE);
        let process = case.system(PROCESS);
        let filament = case.system(FILAMENT);
        match kind {
            "process" => case.compare(&[machine, user], &[filament], true),
            "filament" => case.compare(&[machine, process], &[user], true),
            _ => case.compare(&[user, process], &[filament], true),
        }
    }
}
