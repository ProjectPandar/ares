#![cfg(target_os = "linux")]
//! `Preset.cpp:1907-1932`, `3912-3932`: renamed and library parents of filament and printer presets.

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
const CREALITY_MACHINE: &str = "Creality Ender-3 0.4 nozzle";
const CREALITY_PROCESS: &str = "0.20mm Standard @Creality Ender3 0.4";

struct Case {
    root: PathBuf,
    data: PathBuf,
}

impl Case {
    fn new(label: &str, vendors: &[&str]) -> Self {
        let root = tempfile::Builder::new()
            .prefix(&format!("preset-parents-{label}-"))
            .tempdir_in(artifacts::root_from_env().unwrap())
            .unwrap()
            .keep();
        let data = root.join("data");
        let system = data.join("system");
        fs::create_dir_all(&system).unwrap();
        let profiles = repo_root().join("OrcaSlicer/resources/profiles");
        for vendor in vendors {
            for name in [vendor.to_string(), format!("{vendor}.json")] {
                std::os::unix::fs::symlink(profiles.join(&name), system.join(&name)).unwrap();
            }
        }
        Self { root, data }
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

    fn compare(&self, settings: &[PathBuf], filaments: &[PathBuf], code: i32) {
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
        argv.extend(["--slice", "0", "--outputdir", "out"].map(OsString::from));
        argv.push(repo_root().join(STL).into());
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
            files.retain(|name| name != "00000.log");
            (files, result_comparison_bytes(&report))
        };
        assert_eq!(observe("ares"), observe("native"), "{root:?}");
        if code == 0 {
            let read = |engine: &str| gcode(&root.join(engine).join("cwd"));
            assert!(read("ares") == read("native"), "G-code differs: {root:?}");
        }
    }

    fn native_gcode(&self) -> String {
        String::from_utf8(gcode(&self.root.join("native/cwd"))).unwrap()
    }
}

fn creality_files(case: &Case, filament_parent: &str, typed: bool) -> (Vec<PathBuf>, Vec<PathBuf>) {
    let mut machine = json!({
        "inherits": CREALITY_MACHINE,
        "printer_settings_id": "My printer"
    });
    let mut process = json!({
        "inherits": CREALITY_PROCESS,
        "print_settings_id": "My process",
        "wall_loops": "3"
    });
    let mut filament = json!({
        "inherits": filament_parent,
        "filament_settings_id": ["My filament"],
        "filament_id": "Pxyz"
    });
    if typed {
        machine["type"] = json!("machine");
        process["type"] = json!("process");
        filament["type"] = json!("filament");
    }
    let settings = [
        case.write("machine/My printer.json", machine),
        case.write("process/My process.json", process),
    ];
    let filament = case.write("filament/My filament.json", filament);
    (settings.to_vec(), vec![filament])
}

#[test]
fn typed_filament_parent_renamed_from_system_name() {
    let case = Case::new("renamed-filament", &["Creality", "OrcaFilamentLibrary"]);
    let (settings, filaments) = creality_files(&case, "Creality Generic PLA", true);
    case.compare(&settings, &filaments, 0);
    assert!(case.native_gcode().contains(
        "; inherits_group = \"0.20mm Standard @Creality Ender3 0.4\";\"Generic PLA @Creality\";"
    ));
}

#[test]
fn untyped_filament_parent_renamed_from_system_name() {
    let case = Case::new(
        "untyped-renamed-filament",
        &["Creality", "OrcaFilamentLibrary"],
    );
    let (settings, filaments) = creality_files(&case, "Creality Generic PLA", false);
    case.compare(&settings, &filaments, 0);
    assert!(case.native_gcode().contains(
        "; inherits_group = \"0.20mm Standard @Creality Ender3 0.4\";\"Generic PLA @Creality\";"
    ));
}

#[test]
fn filament_parent_falls_back_to_the_orca_filament_library() {
    let case = Case::new("library-fallback", &["Creality", "OrcaFilamentLibrary"]);
    let (settings, filaments) = creality_files(&case, "Foo Generic ABS @Bar", true);
    case.compare(&settings, &filaments, 0);
    assert!(case.native_gcode().contains(
        "; inherits_group = \"0.20mm Standard @Creality Ender3 0.4\";\"Generic ABS @System\";"
    ));
}

#[test]
fn printer_parent_renamed_from_system_name() {
    let case = Case::new(
        "renamed-printer",
        &["Ginger Additive", "OrcaFilamentLibrary"],
    );
    let machine = case.write(
        "machine/My printer.json",
        json!({
            "type": "machine",
            "inherits": "ginger G1 1.2 nozzle",
            "printer_settings_id": "My printer"
        }),
    );
    let process = case.write(
        "process/My process.json",
        json!({
            "type": "process",
            "inherits": "0.60mm Standard",
            "print_settings_id": "My process",
            "wall_loops": "3"
        }),
    );
    let filament = case.write(
        "filament/My filament.json",
        json!({
            "type": "filament",
            "inherits": "Generic PLA @Ginger",
            "filament_settings_id": ["My filament"],
            "filament_id": "Pxyz"
        }),
    );
    case.compare(&[machine, process], &[filament], 0);
    assert!(case.native_gcode().contains(
        "; inherits_group = \"0.60mm Standard\";\"Generic PLA @Ginger\";\"Ginger G1 1.2 nozzle\""
    ));
}

#[test]
fn exact_parent_name_wins_over_another_presets_renamed_from() {
    let case = Case::new("parent-order", &["Creality", "OrcaFilamentLibrary"]);
    let vendor = case.data.join("system/OrderVendor");
    fs::create_dir_all(vendor.join("filament")).unwrap();
    fs::write(
        case.data.join("system/OrderVendor.json"),
        json!({
            "name": "OrderVendor",
            "version": "02.05.00.00",
            "force_update": "0",
            "description": "test",
            "machine_model_list": [],
            "process_list": [],
            "filament_list": [
                {"name": "Order Old", "sub_path": "filament/old.json"},
                {"name": "Order New", "sub_path": "filament/new.json"}
            ],
            "machine_list": []
        })
        .to_string(),
    )
    .unwrap();
    fs::write(
        vendor.join("filament/old.json"),
        json!({
            "type": "filament",
            "name": "Order Old",
            "from": "system",
            "instantiation": "true",
            "version": "2.5.0.0",
            "inherits": "Generic PLA @System",
            "filament_id": "Pold",
            "filament_flow_ratio": ["0.5"]
        })
        .to_string(),
    )
    .unwrap();
    fs::write(
        vendor.join("filament/new.json"),
        json!({
            "type": "filament",
            "name": "Order New",
            "renamed_from": "Order Old",
            "from": "system",
            "instantiation": "true",
            "version": "2.5.0.0",
            "inherits": "Order Old",
            "filament_id": "Pnew"
        })
        .to_string(),
    )
    .unwrap();
    let machine = case.write(
        "machine/My printer.json",
        json!({
            "type": "machine",
            "inherits": CREALITY_MACHINE,
            "printer_settings_id": "My printer"
        }),
    );
    let process = case.write(
        "process/My process.json",
        json!({
            "type": "process",
            "inherits": CREALITY_PROCESS,
            "print_settings_id": "My process",
            "wall_loops": "3"
        }),
    );
    let filament = case.write(
        "filament/My filament.json",
        json!({
            "type": "filament",
            "inherits": "Order Old",
            "filament_settings_id": ["My filament"],
            "filament_id": "Pxyz"
        }),
    );
    case.compare(&[machine, process], &[filament], 0);
    assert!(
        case.native_gcode()
            .contains("; inherits_group = \"0.20mm Standard @Creality Ender3 0.4\";\"Order Old\";")
    );
}
