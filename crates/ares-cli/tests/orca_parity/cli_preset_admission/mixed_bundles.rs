//! `OrcaSlicer.cpp:2084-2135`: mixing `"from": "system"` files with `"from": "User"`
//! presets from `--datadir` resolves each side in its own bundle without colliding.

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

struct MixedCase {
    root: PathBuf,
    data: PathBuf,
}

impl MixedCase {
    fn new(label: &str) -> Self {
        let root = tempfile::Builder::new()
            .prefix(&format!("mixed-preset-bundles-{label}-"))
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

    fn write_user(&self, rel: &str, mut value: Value) -> PathBuf {
        let file = self.data.join("user/default").join(rel);
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        value["from"] = "User".into();
        value["version"] = "2.5.0.0".into();
        value["name"] = file.file_stem().unwrap().to_str().unwrap().into();
        fs::write(&file, value.to_string()).unwrap();
        file
    }

    fn compare(&self, settings: &[PathBuf], filaments: &[PathBuf]) {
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
fn same_datadir_system_machine_and_user_process_resolve_without_collision() {
    let case = MixedCase::new("same-tree");
    let machine = case
        .data
        .join("system/BBL/machine/Bambu Lab X1 Carbon 0.4 nozzle.json");
    let filament = case
        .data
        .join("system/BBL/filament/Bambu PLA Basic @BBL X1C.json");
    let process = case.write_user(
        "process/UserProcSameTree.json",
        json!({
            "type": "process",
            "inherits": "0.20mm Standard @BBL X1C",
            "wall_loops": "4",
            "sparse_infill_density": "25%"
        }),
    );
    case.compare(&[machine, process], &[filament]);
}

#[test]
fn external_system_machine_and_datadir_user_process_resolve_without_collision() {
    let case = MixedCase::new("cross-tree");
    let profiles = repo_root().join("OrcaSlicer/resources/profiles");
    let machine = profiles.join("BBL/machine/Bambu Lab X1 Carbon 0.4 nozzle.json");
    let filament = profiles.join("BBL/filament/Bambu PLA Basic @BBL X1C.json");
    let process = case.write_user(
        "process/UserProcCrossTree.json",
        json!({
            "type": "process",
            "inherits": "0.20mm Standard @BBL X1C",
            "wall_loops": "4"
        }),
    );
    case.compare(&[machine, process], &[filament]);
}

#[test]
fn user_settings_followed_by_system_filament_resolve_without_collision() {
    let case = MixedCase::new("user-then-system");
    let machine = case.write_user(
        "machine/UserMachFirst.json",
        json!({
            "type": "machine",
            "inherits": "Bambu Lab X1 Carbon 0.4 nozzle",
            "retraction_length": ["1.1"]
        }),
    );
    let process = case.write_user(
        "process/UserProcFirst.json",
        json!({
            "type": "process",
            "inherits": "0.20mm Standard @BBL X1C",
            "wall_loops": "3"
        }),
    );
    let system_filament = case
        .data
        .join("system/BBL/filament/Bambu PLA Basic @BBL X1C.json");
    case.compare(&[machine, process], &[system_filament]);
}
