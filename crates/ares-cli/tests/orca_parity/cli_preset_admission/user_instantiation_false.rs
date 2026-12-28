//! `Preset.cpp:1904-1905,2125`, `PresetBundle.cpp:585-599`, `OrcaSlicer.cpp:2121-2123`:
//! CLI `--load-settings` and `--load-filaments` resolve `"from": "User"` and flattened
//! root presets even when `"instantiation": "false"`, while keeping inherited system
//! abstract presets rejected.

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

struct InstantiationCase {
    root: PathBuf,
    data: PathBuf,
}

impl InstantiationCase {
    fn new(label: &str) -> Self {
        let root = tempfile::Builder::new()
            .prefix(&format!("instantiation-false-{label}-"))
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

    fn compare(&self, settings: &[PathBuf], filaments: &[PathBuf], expect_ok: bool) {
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
            native.status.success(),
            expect_ok,
            "{root:?}: native rc={:?}, stderr={}",
            native.status.code(),
            String::from_utf8_lossy(&native.stderr)
        );
        let ares = run(&stage_installed_cli(root), root, "ares", &argv);
        assert_eq!(
            ares.status.code(),
            native.status.code(),
            "{root:?}: exit mismatch\nares stderr: {}\nnative stderr: {}",
            String::from_utf8_lossy(&ares.stderr),
            String::from_utf8_lossy(&native.stderr),
        );
        assert_eq!(ares.stdout, native.stdout, "{root:?}: stdout mismatch");
        assert_eq!(ares.stderr, native.stderr, "{root:?}: stderr mismatch");
        let observe = |engine: &str| {
            let cwd = root.join(engine).join("cwd");
            let report = fs::read(cwd.join("out/result.json")).unwrap_or_default();
            let mut files = inventory(&cwd);
            files.retain(|name| name != "00000.log");
            (files, result_comparison_bytes(&report))
        };
        assert_eq!(observe("ares"), observe("native"), "{root:?}");
        if expect_ok {
            let read = |engine: &str| gcode(&root.join(engine).join("cwd"));
            assert!(read("ares") == read("native"), "G-code differs: {root:?}");
        }
    }
}

#[test]
fn user_process_with_instantiation_false_matches_native() {
    let case = InstantiationCase::new("user-proc");
    let profiles = repo_root().join("OrcaSlicer/resources/profiles");
    let machine = profiles.join("BBL/machine/Bambu Lab X1 Carbon 0.4 nozzle.json");
    let filament = profiles.join("BBL/filament/Bambu PLA Basic @BBL X1C.json");
    let user_proc = case.write_user(
        "process/UserProcInstFalse.json",
        json!({
            "type": "process",
            "inherits": "0.20mm Standard @BBL X1C",
            "instantiation": "false",
            "wall_loops": "3",
            "compatible_printers": ["Bambu Lab X1 Carbon 0.4 nozzle"]
        }),
    );
    case.compare(&[machine, user_proc], &[filament], true);
}

#[test]
fn user_filament_with_instantiation_false_matches_native() {
    let case = InstantiationCase::new("user-fil");
    let profiles = repo_root().join("OrcaSlicer/resources/profiles");
    let machine = profiles.join("BBL/machine/Bambu Lab X1 Carbon 0.4 nozzle.json");
    let process = profiles.join("BBL/process/0.20mm Standard @BBL X1C.json");
    let user_fil = case.write_user(
        "filament/UserFilInstFalse.json",
        json!({
            "type": "filament",
            "inherits": "Bambu PLA Basic @BBL X1C",
            "instantiation": "false",
            "nozzle_temperature": ["215"],
            "compatible_printers": ["Bambu Lab X1 Carbon 0.4 nozzle"]
        }),
    );
    case.compare(&[machine, process], &[user_fil], true);
}

#[test]
fn system_instantiation_false_root_slices_while_inherited_rejects() {
    let profiles = repo_root().join("OrcaSlicer/resources/profiles");
    let machine = profiles.join("BBL/machine/Bambu Lab X1 Carbon 0.4 nozzle.json");
    let filament = profiles.join("BBL/filament/Bambu PLA Basic @BBL X1C.json");

    let root_case = InstantiationCase::new("sys-root");
    let sys_root = profiles.join("BBL/process/fdm_process_common.json");
    root_case.compare(
        &[machine.clone(), sys_root],
        std::slice::from_ref(&filament),
        true,
    );

    let inh_case = InstantiationCase::new("sys-inherited");
    let sys_inh = profiles.join("BBL/process/fdm_process_bbl_020.json");
    inh_case.compare(&[machine, sys_inh], &[filament], false);
}
