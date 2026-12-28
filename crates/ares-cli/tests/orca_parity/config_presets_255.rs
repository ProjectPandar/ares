#![cfg(target_os = "linux")]
//! OrcaSlicer v2.5.5 configuration and preset loading parity: sibling user-preset inheritance
//! (`c8573bb5`), device option value counts (`f397dfb7`), and the moved small-support object
//! options (`d3d00931`).

use std::{
    ffi::OsString,
    fs,
    io::{Cursor, Read, Write},
    path::{Path, PathBuf},
};

use serde_json::{Value, json};

use crate::{
    OrcaRunner, artifacts,
    case_support::{
        cli_compatible_expression_group::stage_installed_cli,
        cli_no_check::{inventory, run},
    },
    native_wall_clock::result_comparison_bytes,
    runner::repo_root,
};

const STL: &str = "tests/parity/cube10.stl";
const X1C: &str = "tests/parity/adaptive-cubic-bodies/x1c-stock.3mf";
const CREALITY_PROCESS: &str = "0.20mm Standard @Creality Ender3 0.4";
const PLA_BASIC: &str = "Bambu PLA Basic @BBL X1C";
const PETG_BASIC: &str = "Bambu PETG Basic @BBL X1C";

struct Case {
    root: PathBuf,
    data: PathBuf,
}

impl Case {
    fn new(label: &str, vendors: &[&str]) -> Self {
        let root = tempfile::Builder::new()
            .prefix(&format!("config-presets-255-{label}-"))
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

    fn write_user(&self, rel: &str, mut preset: Value) -> PathBuf {
        let file = self.data.join("user/default").join(rel);
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        preset["version"] = "2.5.5.0".into();
        preset["from"] = "User".into();
        preset["name"] = file.file_stem().unwrap().to_str().unwrap().into();
        fs::write(&file, preset.to_string()).unwrap();
        file
    }

    fn run_both(&self, runner: &OrcaRunner, argv: &[OsString]) -> bool {
        fs::write(self.root.join("argv"), format!("{argv:?}\n")).unwrap();
        let native = run(runner.bin(), &self.root, "native", argv);
        let ares = run(&stage_installed_cli(&self.root), &self.root, "ares", argv);
        assert_eq!(ares.status.code(), native.status.code(), "{:?}", self.root);
        assert_eq!(ares.stdout, native.stdout, "{:?}", self.root);
        assert_eq!(ares.stderr, native.stderr, "{:?}", self.root);
        let cwd = |engine: &str| self.root.join(engine).join("cwd");
        let report = |engine: &str| {
            let bytes = fs::read(cwd(engine).join("out/result.json")).unwrap_or_default();
            result_comparison_bytes(&bytes)
        };
        assert_eq!(report("ares"), report("native"), "{:?}", self.root);
        let mut native_files = inventory(&cwd("native"));
        let mut ares_files = inventory(&cwd("ares"));
        native_files.retain(|name| name != "00000.log");
        ares_files.retain(|name| name != "00000.log");
        assert_eq!(ares_files, native_files, "{:?}", self.root);
        native.status.success()
    }
}

fn arg(value: impl Into<OsString>) -> OsString {
    value.into()
}

#[test]
fn sibling_user_process_presets_load_in_any_order_and_missing_parent_is_skipped() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let case = Case::new("sibling", &["Creality", "OrcaFilamentLibrary"]);
    let parent = case.write_user(
        "process/ZZ Parent.json",
        json!({
            "type": "process",
            "inherits": CREALITY_PROCESS,
            "print_settings_id": "ZZ Parent",
            "wall_loops": "4"
        }),
    );
    let child = case.write_user(
        "process/AA Child.json",
        json!({
            "type": "process",
            "inherits": "ZZ Parent",
            "print_settings_id": "AA Child",
            "sparse_infill_density": "30%"
        }),
    );
    let grandchild = case.write_user(
        "process/00 Grandchild.json",
        json!({
            "type": "process",
            "inherits": "AA Child",
            "print_settings_id": "00 Grandchild",
            "top_shell_layers": "5"
        }),
    );
    let orphan = case.write_user(
        "process/MM Orphan.json",
        json!({
            "type": "process",
            "inherits": "No Such Parent",
            "print_settings_id": "MM Orphan"
        }),
    );
    let system_child = case.write_user(
        "process/NN System Child.json",
        json!({
            "type": "process",
            "inherits": CREALITY_PROCESS,
            "print_settings_id": "NN System Child",
            "wall_loops": "2"
        }),
    );
    // Parent is named after child alphabetically, grandchild before both, and an orphan sits beside them.
    assert!(parent.exists() && child.exists() && grandchild.exists() && orphan.exists());
    for file in [&child, &grandchild, &system_child] {
        let argv = vec![
            arg("--datadir"),
            case.data.clone().into(),
            arg("--load-settings"),
            file.clone().into(),
            arg("--slice"),
            arg("0"),
            arg("--outputdir"),
            arg("out"),
            repo_root().join(STL).into(),
        ];
        let success = case.run_both(&runner, &argv);
        assert!(success, "{:?}: {}", case.root, file.display());
        assert_eq!(
            gcode(&case.root.join("ares/cwd")),
            gcode(&case.root.join("native/cwd")),
            "{:?}",
            case.root
        );
    }
}

fn patch_project_settings(model: &Path, patch: impl Fn(&mut Value)) -> Vec<u8> {
    let mut archive = zip::ZipArchive::new(Cursor::new(fs::read(model).unwrap())).unwrap();
    let mut output = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for index in 0..archive.len() {
        let mut file = archive.by_index(index).unwrap();
        let options =
            zip::write::SimpleFileOptions::default().compression_method(file.compression());
        let mut bytes = Vec::new();
        file.read_to_end(&mut bytes).unwrap();
        output.start_file(file.name(), options).unwrap();
        if file.name() == "Metadata/project_settings.config" {
            let mut settings: Value = serde_json::from_slice(&bytes).unwrap();
            patch(&mut settings);
            output.write_all(settings.to_string().as_bytes()).unwrap();
        } else {
            output.write_all(&bytes).unwrap();
        }
    }
    output.finish().unwrap().into_inner()
}

fn read_project_settings(path: &Path) -> Value {
    let mut archive = zip::ZipArchive::new(Cursor::new(fs::read(path).unwrap())).unwrap();
    let mut file = archive.by_name("Metadata/project_settings.config").unwrap();
    serde_json::from_reader(&mut file).unwrap()
}

fn gcode(cwd: &Path) -> Vec<u8> {
    fs::read(cwd.join("out/plate_1.gcode")).unwrap()
}

#[test]
fn filament_device_values_and_user_presets_survive_reopening_projects() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    for (label, user_presets, names, values, counts) in [
        (
            "one-system",
            false,
            vec![PLA_BASIC.to_owned()],
            json!(["40"]),
            None,
        ),
        (
            "one-user",
            true,
            vec!["Plain PLA".to_owned()],
            json!(["40"]),
            Some(json!(["filament_dev_ams_drying_temperature:1"])),
        ),
        (
            "two-user-saved",
            true,
            vec!["Plain PLA".to_owned(), "Custom PLA".to_owned()],
            json!(["40", "45", "50", "55", "60"]),
            Some(json!(["filament_dev_ams_drying_temperature:1,4"])),
        ),
        (
            "two-user-guessed",
            true,
            vec!["Plain PLA".to_owned(), "Custom PLA".to_owned()],
            json!(["40", "45", "50", "55", "60"]),
            None,
        ),
        (
            "two-system-missing-parent",
            true,
            vec![PLA_BASIC.to_owned(), "Missing Parent".to_owned()],
            json!(["40", "45", "50"]),
            None,
        ),
    ] {
        let case = Case::new(label, &["BBL", "OrcaFilamentLibrary"]);
        if user_presets {
            case.write_user(
                "filament/Plain PLA.json",
                json!({
                    "type": "filament",
                    "inherits": PLA_BASIC,
                    "filament_settings_id": ["Plain PLA"],
                    "filament_id": "P00001",
                    "filament_dev_ams_drying_temperature": ["40"],
                    "filament_dev_ams_drying_time": ["6"]
                }),
            );
            case.write_user(
                "filament/Custom PLA.json",
                json!({
                    "type": "filament",
                    "inherits": PLA_BASIC,
                    "filament_settings_id": ["Custom PLA"],
                    "filament_id": "P00002",
                    "filament_dev_ams_drying_temperature": ["45", "50", "55", "60"],
                    "filament_dev_ams_drying_time": ["6", "8", "10", "12"]
                }),
            );
            case.write_user(
                "filament/Missing Parent.json",
                json!({
                    "type": "filament",
                    "inherits": "No Such Filament Parent",
                    "filament_settings_id": ["Missing Parent"],
                    "filament_id": "P00003"
                }),
            );
        }
        let input = patch_project_settings(&repo_root().join(X1C), |settings| {
            settings["filament_settings_id"] = json!(names);
            settings["filament_colour"] = json!(["#FF0000", "#00FF00"][..names.len()]);
            settings["filament_ids"] = json!(
                names
                    .iter()
                    .map(|_| "P00001".to_owned())
                    .collect::<Vec<_>>()
            );
            settings["filament_dev_ams_drying_temperature"] = values.clone();
            settings["filament_dev_ams_drying_time"] = json!(["6", "6", "8", "10", "12"]);
            settings["filament_dev_ams_drying_ams_limitations"] = json!(["0", "0", "1"]);
            if let Some(counts) = &counts {
                settings["filament_dev_value_count"] = counts.clone();
            } else {
                settings
                    .as_object_mut()
                    .unwrap()
                    .remove("filament_dev_value_count");
            }
        });
        fs::write(case.root.join("input.3mf"), &input).unwrap();
        let argv = vec![
            arg("--datadir"),
            case.data.clone().into(),
            arg("--slice"),
            arg("0"),
            arg("--export-3mf"),
            arg("out.3mf"),
            arg("--outputdir"),
            arg("out"),
            case.root.join("input.3mf").into(),
        ];
        let success = case.run_both(&runner, &argv);
        assert!(success, "{:?}: {label}", case.root);
        let native = read_project_settings(&case.root.join("native/cwd/out/out.3mf"));
        let ares = read_project_settings(&case.root.join("ares/cwd/out/out.3mf"));
        for key in [
            "filament_settings_id",
            "filament_dev_ams_drying_temperature",
            "filament_dev_ams_drying_time",
            "filament_dev_ams_drying_ams_limitations",
            "filament_dev_value_count",
        ] {
            assert_eq!(
                ares.get(key),
                native.get(key),
                "{label}: {key}; {:?}",
                case.root
            );
        }
    }
}

#[test]
fn small_support_perimeter_options_are_object_and_per_variant_in_saved_projects() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let case = Case::new("small-support", &["BBL", "OrcaFilamentLibrary"]);
    let input = patch_project_settings(&repo_root().join(X1C), |settings| {
        settings["filament_settings_id"] = json!([PLA_BASIC, PETG_BASIC]);
        settings["filament_colour"] = json!(["#FF0000", "#00FF00"]);
        settings["filament_ids"] = json!(["P00001", "P00002"]);
        settings["filament_extruder_variant"] =
            json!(["Direct Drive Standard", "Direct Drive Standard"]);
        settings["filament_self_index"] = json!(["1", "2"]);
    });
    fs::write(case.root.join("input.3mf"), &input).unwrap();
    let argv = vec![
        arg("--datadir"),
        case.data.clone().into(),
        arg("--slice"),
        arg("0"),
        arg("--export-3mf"),
        arg("out.3mf"),
        arg("--outputdir"),
        arg("out"),
        case.root.join("input.3mf").into(),
    ];
    let success = case.run_both(&runner, &argv);
    assert!(success, "{:?}", case.root);
    let native = read_project_settings(&case.root.join("native/cwd/out/out.3mf"));
    let ares = read_project_settings(&case.root.join("ares/cwd/out/out.3mf"));
    for key in [
        "small_support_perimeter_speed",
        "small_support_perimeter_threshold",
    ] {
        assert_eq!(ares.get(key), native.get(key), "{key}; {:?}", case.root);
        assert!(native.get(key).is_some(), "{key} missing; {:?}", case.root);
    }
}
