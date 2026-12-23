#![cfg(target_os = "linux")]
//! `OrcaSlicer.cpp:2233-2241`, `PresetBundle.cpp:689-722`: presets saved by the GUI have no `type`.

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

const MACHINE: &str = "machine/My printer.json";
const PROCESS: &str = "process/My process.json";
const FILAMENT: &str = "filament/My filament.json";
const SAVED: &str = "tests/parity/adaptive-cubic-bodies/x1c-stock.3mf";
const STL: &str = "tests/parity/cube10.stl";

struct Case {
    root: PathBuf,
    data: PathBuf,
    datadir: bool,
}

impl Case {
    fn new(label: &str) -> Self {
        let root = tempfile::Builder::new()
            .prefix(&format!("untyped-presets-{label}-"))
            .tempdir_in(artifacts::root_from_env().unwrap())
            .unwrap()
            .keep();
        let data = root.join("data");
        let system = data.join("system");
        fs::create_dir_all(&system).unwrap();
        let profiles = repo_root().join("OrcaSlicer/resources/profiles");
        for name in [
            "BBL",
            "BBL.json",
            "OrcaFilamentLibrary",
            "OrcaFilamentLibrary.json",
        ] {
            std::os::unix::fs::symlink(profiles.join(name), system.join(name)).unwrap();
        }
        let case = Self {
            root,
            data,
            datadir: true,
        };
        for (file, parent, fields) in [
            (MACHINE, "Bambu Lab X1 Carbon 0.4 nozzle", json!({})),
            (
                PROCESS,
                "0.20mm Standard @BBL X1C",
                json!({"wall_loops": "4"}),
            ),
            (FILAMENT, "Bambu PLA Basic @BBL X1C", json!({})),
        ] {
            let mut preset = fields;
            preset["inherits"] = parent.into();
            case.write(file, preset);
        }
        case
    }

    fn file(&self, name: &str) -> PathBuf {
        self.data.join("user/default").join(name)
    }

    /// The metadata of `ConfigBase::save_to_json` (`Config.cpp:1557-1563`): no `type`.
    fn write(&self, name: &str, mut preset: Value) -> PathBuf {
        let file = self.file(name);
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        preset["version"] = "2.5.0.0".into();
        preset["from"] = "User".into();
        preset["name"] = file.file_stem().unwrap().to_str().unwrap().into();
        fs::write(&file, preset.to_string()).unwrap();
        file
    }

    fn link(&self, from: &str, to: &str) {
        let to = self.file(to);
        fs::create_dir_all(to.parent().unwrap()).unwrap();
        fs::hard_link(self.file(from), to).unwrap();
    }

    fn loose_copy(&self, name: &str) -> PathBuf {
        let copy = self.root.join("copy.json");
        fs::copy(self.file(name), &copy).unwrap();
        copy
    }

    /// Runs both programs and compares everything they wrote.
    fn compare(&self, settings: &[PathBuf], filaments: &[PathBuf], model: &str, code: i32) {
        let Some(runner) = OrcaRunner::from_env().unwrap() else {
            return;
        };
        let mut argv: Vec<OsString> = Vec::new();
        if self.datadir {
            argv.extend(["--datadir".into(), self.data.clone().into()]);
        }
        for (option, files) in [
            ("--load-settings", settings),
            ("--load-filaments", filaments),
        ] {
            if !files.is_empty() {
                let list: Vec<_> = files.iter().map(|file| file.to_str().unwrap()).collect();
                argv.extend([option.into(), list.join(";").into()]);
            }
        }
        argv.extend(["--slice", "0", "--outputdir", "out"].map(OsString::from));
        argv.push(repo_root().join(model).into());
        let root = &self.root;
        fs::write(root.join("argv"), format!("{argv:?}\n")).unwrap();
        let native = run(runner.bin(), root, "native", &argv);
        let stderr = String::from_utf8_lossy(&native.stderr);
        assert_eq!(native.status.code(), Some(code), "{root:?}: {stderr}");
        let ares = run(&stage_installed_cli(root), root, "ares", &argv);
        assert_eq!(ares, native, "{root:?}");
        let observe = |engine: &str| {
            let cwd = root.join(engine).join("cwd");
            let report = fs::read(cwd.join("out/result.json")).unwrap();
            let mut files = inventory(&cwd);
            // The collection loader's own log lines are not ported.
            files.retain(|name| name != "00000.log");
            (files, result_comparison_bytes(&report))
        };
        assert_eq!(observe("ares"), observe("native"), "{root:?}");
        if code == 0 {
            let read = |engine: &str| gcode(&root.join(engine).join("cwd"));
            assert!(read("ares") == read("native"), "G-code differs: {root:?}");
        }
    }

    fn refuse(&self, settings: &[PathBuf], filaments: &[PathBuf], model: &str, reason: &str) {
        self.compare(settings, filaments, model, 251);
        let native = self.root.join("native");
        let stderr = fs::read_to_string(native.join("stderr")).unwrap();
        let log = fs::read_to_string(native.join("cwd/00000.log")).unwrap_or_default();
        assert!(
            stderr.contains(reason) || log.contains(reason),
            "{native:?}"
        );
    }
}

#[test]
fn untyped_presets_slice_a_saved_project() {
    let case = Case::new("saved");
    let settings = [case.file(MACHINE), case.file(PROCESS)];
    case.compare(&settings, &[case.file(FILAMENT)], SAVED, 0);
}

#[test]
fn untyped_presets_slice_an_stl() {
    let case = Case::new("stl");
    let settings = [case.file(MACHINE), case.file(PROCESS)];
    let filament = case.write(FILAMENT, json!({"filament_flow_ratio": ["0.9"]}));
    case.compare(&settings, &[filament], STL, 0);
}

#[test]
fn untyped_process_without_a_parent_is_completed_from_its_collection() {
    let case = Case::new("parentless");
    let process = case.write(PROCESS, json!({"wall_loops": "3"}));
    case.compare(&[process], &[], SAVED, 0);
}

#[test]
fn untyped_file_linked_into_a_folder_without_its_parent_stays_unambiguous() {
    let case = Case::new("linked");
    case.link(PROCESS, "filament/My process.json");
    case.compare(&[case.file(PROCESS)], &[], SAVED, 0);
}

#[test]
fn untyped_loose_process_is_refused() {
    let reason = "Preset type could not be resolved";
    let case = Case::new("loose-process");
    let copy = case.loose_copy(PROCESS);
    case.refuse(&[copy], &[], SAVED, reason);
    let case = Case::new("loose-process-stl");
    let settings = [case.file(MACHINE), case.loose_copy(PROCESS)];
    case.refuse(&settings, &[case.file(FILAMENT)], STL, reason);
}

#[test]
fn untyped_loose_filament_is_refused() {
    let case = Case::new("loose-filament");
    let copy = case.loose_copy(FILAMENT);
    case.refuse(&[], &[copy], SAVED, "Preset type could not be resolved");
}

#[test]
fn untyped_user_file_without_a_data_directory_is_refused() {
    let mut case = Case::new("no-datadir");
    case.datadir = false;
    case.refuse(&[case.file(PROCESS)], &[], SAVED, "directory_iterator");
}

#[test]
fn untyped_system_file_outside_a_vendor_tree_is_refused() {
    let case = Case::new("loose-system");
    let copy = case.root.join("copy.json");
    let preset = json!({"name": "S", "from": "system", "version": "2.5.0.0", "wall_loops": "3"});
    fs::write(&copy, preset.to_string()).unwrap();
    case.refuse(&[copy], &[], SAVED, "Preset type could not be resolved");
}

#[test]
fn untyped_file_of_two_types_is_refused() {
    let case = Case::new("two-types");
    let process = case.write(PROCESS, json!({}));
    case.link(PROCESS, "filament/My process.json");
    case.refuse(&[process], &[], SAVED, "Preset type is ambiguous");
}

#[test]
fn untyped_file_loaded_twice_in_one_folder_is_refused() {
    // The process collection matches first; two filaments still end the search.
    let case = Case::new("two-names");
    let process = case.write(PROCESS, json!({}));
    case.link(PROCESS, "filament/A.json");
    case.link(PROCESS, "filament/B.json");
    case.refuse(&[process], &[], SAVED, "Preset identity is ambiguous");
}

#[test]
fn untyped_process_in_load_filaments_is_refused() {
    let reason = "unknown config type process of file";
    let case = Case::new("process-as-filament");
    case.refuse(&[], &[case.file(PROCESS)], SAVED, reason);
    let case = Case::new("process-as-filament-stl");
    let settings = [case.file(MACHINE), case.file(PROCESS)];
    case.refuse(&settings, &[case.file(PROCESS)], STL, reason);
}
