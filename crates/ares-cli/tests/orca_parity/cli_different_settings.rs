#![cfg(target_os = "linux")]
//! `OrcaSlicer.cpp:2161-2208`, `3227-3257`, `3588-3605`: filament and printer
//! columns of `different_settings_to_system`, printer-switch key order, and
//! the user printer preset connection keys of `--export-settings`.

use std::{
    ffi::OsString,
    fs,
    path::{Path, PathBuf},
};

use serde_json::{Value, json};

use crate::{
    OrcaRunner, artifacts,
    case_support::{
        cli_compatible_expression_group::stage_installed_cli,
        cli_no_check::{gcode, inventory, run},
        export_3mf::archive_members,
        export_3mf_sliced_rejection::rewrite_project,
    },
    native_wall_clock::result_comparison_bytes,
    runner::repo_root,
};

const STL: &str = "tests/parity/cube10.stl";
const SAVED: &str = "tests/parity/orca_cli_ender3.3mf";
const MACHINE: &str = "Creality Ender-3 0.4 nozzle";
const PROCESS: &str = "0.20mm Standard @Creality Ender3 0.4";

struct Case {
    root: PathBuf,
    data: PathBuf,
}

impl Case {
    fn new(label: &str) -> Self {
        let root = tempfile::Builder::new()
            .prefix(&format!("different-settings-{label}-"))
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

    fn add_vendor(&self, vendor: &str) {
        let profiles = repo_root().join("OrcaSlicer/resources/profiles");
        let system = self.data.join("system");
        for name in [vendor.to_string(), format!("{vendor}.json")] {
            std::os::unix::fs::symlink(profiles.join(&name), system.join(&name)).unwrap();
        }
    }

    fn file(&self, name: &str) -> PathBuf {
        self.data.join("user/default").join(name)
    }

    fn write(&self, name: &str, mut preset: Value) -> PathBuf {
        let file = self.file(name);
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        preset["version"] = "2.5.0.0".into();
        preset["from"] = "User".into();
        preset["name"] = file.file_stem().unwrap().to_str().unwrap().into();
        fs::write(&file, preset.to_string()).unwrap();
        file
    }

    fn files(&self, typed: bool) -> (Vec<PathBuf>, Vec<PathBuf>) {
        let mut machine = json!({
            "inherits": MACHINE,
            "printer_settings_id": "My printer",
            "retraction_length": ["3.3"]
        });
        let mut process = json!({
            "inherits": PROCESS,
            "print_settings_id": "My process",
            "wall_loops": "5"
        });
        let mut filament = json!({
            "inherits": "Generic PLA @Creality",
            "filament_settings_id": ["My filament"],
            "filament_id": "Pxyz",
            "filament_flow_ratio": ["0.9"]
        });
        if typed {
            machine["type"] = json!("machine");
            process["type"] = json!("process");
            filament["type"] = json!("filament");
        }
        let settings = vec![
            self.write("machine/My printer.json", machine),
            self.write("process/My process.json", process),
        ];
        let filament = self.write("filament/My filament.json", filament);
        (settings, vec![filament])
    }

    fn run_both(&self, action: &[&str], settings: &[PathBuf], filaments: &[PathBuf], model: &Path) {
        let Some(runner) = OrcaRunner::from_env().unwrap() else {
            return;
        };
        let mut argv: Vec<OsString> = vec!["--datadir".into(), self.data.clone().into()];
        for (option, files) in [
            ("--load-settings", settings),
            ("--load-filaments", filaments),
        ] {
            if !files.is_empty() {
                let list: Vec<_> = files.iter().map(|file| file.to_str().unwrap()).collect();
                argv.extend([option.into(), list.join(";").into()]);
            }
        }
        argv.extend(action.iter().map(OsString::from));
        argv.extend(["--outputdir".into(), "out".into(), model.into()]);
        let root = &self.root;
        fs::write(root.join("argv"), format!("{argv:?}\n")).unwrap();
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
        if action.first() == Some(&"--slice") && action.contains(&"--export-3mf") {
            let read = |engine: &str| {
                let path = root.join(engine).join("cwd/out/out.3mf");
                let members = archive_members(&path);
                let settings = members
                    .iter()
                    .find(|(name, _)| name == "Metadata/project_settings.config")
                    .unwrap()
                    .1
                    .clone();
                (settings, gcode(&root.join(engine).join("cwd")))
            };
            assert!(read("ares") == read("native"), "export differs: {root:?}");
        } else if action.first() == Some(&"--slice") {
            let read = |engine: &str| gcode(&root.join(engine).join("cwd"));
            assert!(read("ares") == read("native"), "G-code differs: {root:?}");
        } else {
            let read = |engine: &str| fs::read(root.join(engine).join("cwd/out/s.json")).unwrap();
            assert!(read("ares") == read("native"), "settings differ: {root:?}");
        }
    }

    fn slice(&self, settings: &[PathBuf], filaments: &[PathBuf], model: &str) {
        self.run_both(
            &["--slice", "0"],
            settings,
            filaments,
            &repo_root().join(model),
        );
    }

    fn export_settings(&self, settings: &[PathBuf], filaments: &[PathBuf], model: &str) {
        self.run_both(
            &["--export-settings", "out/s.json"],
            settings,
            filaments,
            &repo_root().join(model),
        );
    }

    fn native_settings(&self) -> Value {
        let path = self.root.join("native/cwd/out/out.3mf");
        let members = archive_members(&path);
        let bytes = &members
            .iter()
            .find(|(name, _)| name == "Metadata/project_settings.config")
            .unwrap()
            .1;
        serde_json::from_slice(bytes).unwrap()
    }
}

#[test]
fn typed_presets_fill_all_different_settings_columns_on_stl() {
    let case = Case::new("stl");
    let (settings, filaments) = case.files(true);
    case.slice(&settings, &filaments, STL);
}

#[test]
fn typed_presets_fill_all_different_settings_columns_on_saved_project() {
    let case = Case::new("saved");
    let (settings, filaments) = case.files(true);
    case.slice(&settings, &filaments, SAVED);
}

#[test]
fn untyped_presets_fill_all_different_settings_columns() {
    let case = Case::new("untyped");
    let (settings, filaments) = case.files(false);
    case.slice(&settings, &filaments, STL);
}

#[test]
fn filament_only_load_fills_the_filament_column() {
    let case = Case::new("filament-only");
    let filament = case.write(
        "filament/My filament.json",
        json!({
            "type": "filament",
            "inherits": "Generic ABS @Creality",
            "filament_settings_id": ["My filament"],
            "filament_id": "Pxyz",
            "filament_flow_ratio": ["0.9"]
        }),
    );
    case.slice(&[], &[filament], SAVED);
}

#[test]
fn machine_and_process_load_fill_the_printer_column() {
    let case = Case::new("machine");
    let machine = case.write(
        "machine/My printer.json",
        json!({
            "type": "machine",
            "inherits": MACHINE,
            "printer_settings_id": "My printer",
            "retraction_length": ["3.3"]
        }),
    );
    let process = case.write(
        "process/My process.json",
        json!({
            "type": "process",
            "inherits": PROCESS,
            "print_settings_id": "My process",
            "wall_loops": "5"
        }),
    );
    case.slice(&[machine, process], &[], SAVED);
}

#[test]
fn printer_switch_appends_compatible_printers_after_process_keys() {
    let case = Case::new("switch");
    let source = fs::read(repo_root().join(SAVED)).unwrap();
    let project = rewrite_project(&source, |name, text| {
        if name != "Metadata/project_settings.config" {
            return text.to_owned();
        }
        let mut doc: Value = serde_json::from_str(text).unwrap();
        doc["wall_loops"] = json!("4");
        doc["print_settings_id"] = json!("Embedded P");
        doc["inherits_group"] = json!([PROCESS, "", ""]);
        doc["different_settings_to_system"] = json!(["wall_loops", "", ""]);
        doc["print_compatible_printers"] = json!([MACHINE]);
        doc["upward_compatible_machine"] = json!(["Creality Ender-3 V2 0.4 nozzle", "M"]);
        serde_json::to_string_pretty(&doc).unwrap()
    });
    let model = case.root.join("switch.3mf");
    fs::write(&model, project).unwrap();
    let machine = repo_root()
        .join("OrcaSlicer/resources/profiles/Creality/machine/Creality Ender-3 V2 0.4 nozzle.json");
    case.run_both(
        &["--slice", "0", "--export-3mf", "out.3mf"],
        &[machine],
        &[],
        &model,
    );
    let settings = case.native_settings();
    assert_eq!(
        settings["different_settings_to_system"][0],
        "wall_loops;compatible_printers"
    );
}

#[test]
fn export_settings_keeps_user_printer_connection_keys() {
    let case = Case::new("export-settings");
    let (settings, filaments) = case.files(true);
    case.export_settings(&settings, &filaments, STL);
    let case = Case::new("export-settings-saved");
    let (settings, filaments) = case.files(true);
    case.export_settings(&settings, &filaments, SAVED);
}

#[test]
fn inherited_two_nozzle_printer_reports_padded_hotend_rates() {
    let case = Case::new("sermoon-two-nozzles");
    let machine = case.write(
        "machine/My Sermoon D3 Pro 0.4 nozzle.json",
        json!({
            "type": "machine",
            "inherits": "Creality Sermoon D3 Pro 0.4 nozzle",
            "printer_settings_id": "My Sermoon D3 Pro 0.4 nozzle"
        }),
    );
    let process = case.write(
        "process/My Sermoon process.json",
        json!({
            "type": "process",
            "inherits": "0.20mm Standard @Creality Sermoon D3 Pro 0.4 nozzle",
            "print_settings_id": "My Sermoon process"
        }),
    );
    let filament = case.write(
        "filament/My Sermoon filament.json",
        json!({
            "type": "filament",
            "inherits": "Hyper PLA @Sermoon D3 Pro-all",
            "filament_settings_id": ["My Sermoon filament"],
            "filament_id": "P709"
        }),
    );
    case.slice(&[machine, process], &[filament], STL);
    let native = String::from_utf8(gcode(&case.root.join("native/cwd"))).unwrap();
    assert!(
        native.lines().any(|line| {
            line == "; different_settings_to_system = ;;\"hotend_cooling_rate;hotend_heating_rate\""
        }),
        "expected padded hotend rates in the printer column"
    );
}

#[path = "cli_different_settings/inherited_copy_mode.rs"]
mod inherited_copy_mode;

#[path = "cli_different_settings/normalized_fdm.rs"]
mod normalized_fdm;
