//! `Preset.cpp:1863, 1883-1898, 1950-1955, 2076, 2112-2150`:
//! user directory error isolation and misplaced key pruning during resolution.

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

struct UserDirCase {
    root: PathBuf,
    data: PathBuf,
}

impl UserDirCase {
    fn new(label: &str) -> Self {
        let root = tempfile::Builder::new()
            .prefix(&format!("user-dir-hygiene-{label}-"))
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

    fn write_raw_user(&self, rel: &str, value: Value) -> PathBuf {
        let file = self.data.join("user/default").join(rel);
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        fs::write(&file, value.to_string()).unwrap();
        file
    }

    fn write_user(&self, rel: &str, mut value: Value) -> PathBuf {
        let file = self.data.join("user/default").join(rel);
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        value["from"] = "User".into();
        value["version"] = "2.5.0.0".into();
        value["name"] = file.file_stem().unwrap().to_str().unwrap().into();
        fs::write(&file, value.to_string()).unwrap();
        file
    }

    fn compare_slice(&self, settings: &[PathBuf], filaments: &[PathBuf]) {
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
            Some(0),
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
        let read = |engine: &str| gcode(&root.join(engine).join("cwd"));
        assert!(read("ares") == read("native"), "G-code differs: {root:?}");
    }
}

#[test]
fn invalid_nil_neighbor_in_user_directory_does_not_poison_valid_user_preset() {
    let case = UserDirCase::new("nil-neighbor");
    let machine = case
        .data
        .join("system/BBL/machine/Bambu Lab X1 Carbon 0.4 nozzle.json");
    let filament = case
        .data
        .join("system/BBL/filament/Bambu PLA Basic @BBL X1C.json");
    case.write_user(
        "process/base/UserProcBase.json",
        json!({
            "type": "process",
            "inherits": "0.20mm Standard @BBL X1C",
            "instantiation": "true",
            "wall_loops": "3"
        }),
    );
    let child = case.write_user(
        "process/UserProcChild.json",
        json!({
            "type": "process",
            "inherits": "UserProcBase",
            "instantiation": "true",
            "sparse_infill_density": "30%"
        }),
    );
    case.write_user(
        "filament/UnrelatedInvalidNil.json",
        json!({
            "type": "filament",
            "inherits": "Bambu PLA Basic @BBL X1C",
            "instantiation": "true",
            "retraction_length": ["nil"]
        }),
    );
    case.compare_slice(&[machine, child], &[filament]);
}

#[test]
fn nameless_neighbor_in_user_directory_does_not_poison_valid_user_preset() {
    let case = UserDirCase::new("nameless-neighbor");
    let machine = case
        .data
        .join("system/BBL/machine/Bambu Lab X1 Carbon 0.4 nozzle.json");
    let filament = case
        .data
        .join("system/BBL/filament/Bambu PLA Basic @BBL X1C.json");
    let process = case.write_user(
        "process/ValidUserProc.json",
        json!({
            "type": "process",
            "inherits": "0.20mm Standard @BBL X1C",
            "instantiation": "true",
            "wall_loops": "4"
        }),
    );
    case.write_raw_user(
        "filament/NamelessNeighbor.json",
        json!({
            "type": "filament",
            "from": "User",
            "version": "2.5.0.0",
            "inherits": "Bambu PLA Basic @BBL X1C",
            "instantiation": "true",
            "nozzle_temperature": ["215"]
        }),
    );
    case.compare_slice(&[machine, process], &[filament]);
}

#[test]
fn user_filament_invalid_colour_key_is_removed_like_native() {
    let case = UserDirCase::new("invalid-colour-key");
    let machine = case
        .data
        .join("system/BBL/machine/Bambu Lab X1 Carbon 0.4 nozzle.json");
    let process = case
        .data
        .join("system/BBL/process/0.20mm Standard @BBL X1C.json");
    case.write_user(
        "filament/base/base/UserFilBase.json",
        json!({
            "type": "filament",
            "inherits": "Bambu PLA Basic @BBL X1C",
            "instantiation": "true",
            "nozzle_temperature": ["215"],
            "filament_flow_ratio": ["0.96"],
            "filament_retraction_length": ["1.2"]
        }),
    );
    let child = case.write_user(
        "filament/base/UserFilChild.json",
        json!({
            "type": "filament",
            "inherits": "UserFilBase",
            "instantiation": "true",
            "nozzle_temperature": ["222"],
            "filament_retraction_length": ["nil"],
            "filament_colour": ["#11AA22"]
        }),
    );
    case.compare_slice(&[machine, process], &[child]);
}
