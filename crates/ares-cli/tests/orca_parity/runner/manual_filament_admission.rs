use std::{fs, process::Command};

use serde_json::{Map, Value, json};

use super::{
    CaseInputs, OrcaRunner, application, profile_entry::plater_archive::rewrite_archive, repo_root,
    snapmaker_u1, stages,
};
use crate::presets::VendorProfiles;

const MESSAGE: &str = "Some filaments cannot be printed on the extruder mapped to.";

#[test]
fn u1_rejects_used_slot_on_unsupported_physical_extruder() {
    mixed_u1([3, 3, 3], true);
}

#[test]
fn u1_ignores_unused_slot_on_unsupported_physical_extruder() {
    mixed_u1([3, 1, 7], false);
}

fn mixed_u1(masks: [i32; 3], rejects: bool) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let slots = [1, 3];
    let base = snapmaker_u1::configure(&snapmaker_u1::export(&runner, "0.4+0.6", &slots), &slots);
    let project = rewrite_archive(&base, |name, text| {
        if name != "Metadata/project_settings.config" {
            return None;
        }
        let mut settings: Value = serde_json::from_str(text).unwrap();
        assert_eq!(settings["filament_printable"], json!(["3", "3", "7"]));
        settings["filament_printable"] = json!(masks.map(|mask| mask.to_string()));
        Some(settings.to_string())
    });
    compare(&runner, &project, rejects, true);
}

#[test]
fn h2c_rejects_right_only_tpu_mapped_left() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let repo = repo_root();
    let profiles =
        VendorProfiles::load(&repo.join("OrcaSlicer/resources/profiles"), "BBL").unwrap();
    let printer = "Bambu Lab H2C 0.8 nozzle";
    let machine = profiles.machine(printer).unwrap();
    let process = profiles
        .process("0.40mm Standard @BBL H2C 0.8 nozzle")
        .unwrap();
    let filaments = [
        "Bambu PLA Basic @BBL H2C 0.8 nozzle",
        "Bambu TPU 85A @BBL H2C",
    ]
    .map(|name| profiles.filament(name).unwrap());
    let inputs = CaseInputs {
        label: printer,
        machine: &machine,
        process: &process,
        filaments: &filaments,
    };
    let cube = repo.join("tests/parity/cube10.stl");
    let second = runner.work_dir().join("second.stl");
    fs::copy(&cube, &second).unwrap();
    let base = runner
        .export_case_multi(&inputs, &Map::new(), &[&cube, &second], &[1, 2])
        .unwrap();
    let project = rewrite_archive(&base.project, |name, text| match name {
        "Metadata/project_settings.config" => {
            let mut settings: Value = serde_json::from_str(text).unwrap();
            assert_eq!(settings["filament_printable"][1], "2");
            for (key, value) in [
                ("filament_map_mode", json!("Manual")),
                ("filament_map", json!(["2", "1"])),
                ("filament_map_2", json!(["2", "1"])),
                ("filament_nozzle_map", json!(["1", "0"])),
                ("filament_volume_map", json!(["0", "0"])),
                ("nozzle_volume_type", json!(["Standard", "Standard"])),
                (
                    "flush_volumes_matrix",
                    json!(["0", "120", "145", "0", "0", "160", "185", "0"]),
                ),
                ("enable_prime_tower", json!("1")),
                ("wipe_tower_x", json!(["205"])),
                ("wipe_tower_y", json!(["220"])),
            ] {
                settings[key] = value;
            }
            Some(settings.to_string())
        }
        "Metadata/model_settings.config" => {
            let auto = r#"<metadata key="filament_map_mode" value="Auto For Flush"/>"#;
            assert!(text.contains(auto));
            Some(text.replace(
                auto,
                concat!(
                    r#"<metadata key="filament_map_mode" value="Manual"/>"#,
                    r#"<metadata key="filament_maps" value="2 1"/>"#
                ),
            ))
        }
        _ => None,
    });
    compare(&runner, &project, true, false);
    let error = tokio::runtime::Builder::new_current_thread()
        .build()
        .unwrap()
        .block_on(application::slice_project_plate_validated(
            &project,
            ares_core::GenerationMetadata::default(),
            Some(1),
            &ares_core::ConfigOverrides::default(),
            ares_core::SlicerContext::new(0),
        ))
        .unwrap_err();
    assert!(matches!(
        error,
        ares_core::SliceError::FilamentHeadGrouping {
            mode: ares_core::ProjectFilamentMapMode::Manual,
            ..
        }
    ));
    assert_eq!(
        error.to_string(),
        "Grouping error: TPU cannot be placed in the left nozzle"
    );
}

fn compare(runner: &OrcaRunner, project: &[u8], rejects: bool, all_plates: bool) {
    let root = runner.work_dir();
    let input = root.join("mapped.3mf");
    fs::write(&input, project).unwrap();
    let native_dir = root.join("native");
    let ares_dir = root.join("ares");
    fs::create_dir(&native_dir).unwrap();
    fs::create_dir(&ares_dir).unwrap();
    let plate = if all_plates { "0" } else { "1" };
    let native = stages::run_live(
        runner.bin(),
        [
            "--slice",
            plate,
            "--outputdir",
            native_dir.to_str().unwrap(),
            input.to_str().unwrap(),
        ]
        .map(str::to_owned),
        stages::Stage::Slice,
        root,
    );
    if rejects {
        assert_eq!(
            native.unwrap_err().captured.unwrap().code,
            Some(188),
            "{root:?}"
        );
        assert_rejected(&native_dir);
    } else {
        native.unwrap();
        assert!(native_dir.join("plate_1.gcode").is_file(), "{root:?}");
    }
    let ares = if all_plates {
        Command::new(env!("CARGO_BIN_EXE_ares"))
            .args(["--slice", plate, "--outputdir"])
            .arg(&ares_dir)
            .arg(&input)
            .output()
    } else {
        application::cli_command()
            .args(["slice", "--plate", plate, "-o"])
            .arg(ares_dir.join("plate_1.gcode"))
            .arg(&input)
            .output()
    }
    .unwrap();
    fs::write(ares_dir.join("stdout"), ares.stdout).unwrap();
    fs::write(ares_dir.join("stderr"), ares.stderr).unwrap();
    fs::write(ares_dir.join("exit"), ares.status.to_string()).unwrap();
    if rejects {
        assert_eq!(ares.status.code(), Some(188), "{root:?}");
        assert_rejected(&ares_dir);
    } else {
        assert!(ares.status.success(), "{root:?}");
        assert!(ares_dir.join("plate_1.gcode").is_file(), "{root:?}");
    }
}

fn assert_rejected(directory: &std::path::Path) {
    let result: Value =
        serde_json::from_slice(&fs::read(directory.join("result.json")).unwrap()).unwrap();
    assert_eq!(result["return_code"], -68, "{directory:?}");
    assert_eq!(result["plate_index"], 1, "{directory:?}");
    assert_eq!(result["error_string"], MESSAGE, "{directory:?}");
    assert!(!directory.join("plate_1.gcode").exists(), "{directory:?}");
}

#[test]
fn short_manual_filament_map_missing_used_slot_rejects() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let source = include_bytes!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../tests/parity/filament-group-flush-mechanisms/x2d_pla_other_layers_ascending_custom_order.3mf"
    ));
    let project = rewrite_archive(source, |name, text| match name {
        "Metadata/project_settings.config" => {
            let mut settings: Value = serde_json::from_str(text).unwrap();
            settings["filament_map"] = json!(["2"]);
            settings["filament_map_mode"] = json!("Manual");
            settings["prime_tower_skip_points"] = json!("0");
            Some(settings.to_string())
        }
        "Metadata/model_settings.config" => Some(
            text.replace(
                r#"<metadata key="filament_maps" value="1 1 1" />"#,
                r#"<metadata key="filament_maps" value="2" />"#,
            )
            .replace(
                r#"<metadata key="filament_map_mode" value="Auto For Flush" />"#,
                r#"<metadata key="filament_map_mode" value="Manual" />"#,
            ),
        ),
        _ => None,
    });
    compare(&runner, &project, true, true);
}

#[test]
fn short_manual_filament_map_cli_option_missing_used_slot_rejects() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let source = include_bytes!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../tests/parity/filament-group-flush-mechanisms/x2d_pla_other_layers_ascending_custom_order.3mf"
    ));
    let root = runner.work_dir();
    let input = root.join("short-cli.3mf");
    fs::write(&input, source).unwrap();
    let native_dir = root.join("short-cli-native");
    let ares_dir = root.join("short-cli-ares");
    fs::create_dir(&native_dir).unwrap();
    fs::create_dir(&ares_dir).unwrap();
    let native = stages::run_live(
        runner.bin(),
        [
            "--slice",
            "0",
            "--filament-map",
            "2",
            "--filament-map-mode",
            "Manual",
            "--outputdir",
            native_dir.to_str().unwrap(),
            input.to_str().unwrap(),
        ]
        .map(str::to_owned),
        stages::Stage::Slice,
        root,
    );
    assert_eq!(
        native.unwrap_err().captured.unwrap().code,
        Some(188),
        "{root:?}"
    );
    assert_rejected(&native_dir);
    let ares = Command::new(env!("CARGO_BIN_EXE_ares"))
        .args([
            "--slice",
            "0",
            "--filament-map",
            "2",
            "--filament-map-mode",
            "Manual",
            "--outputdir",
        ])
        .arg(&ares_dir)
        .arg(&input)
        .output()
        .unwrap();
    assert_eq!(ares.status.code(), Some(188), "{root:?}");
    assert_rejected(&ares_dir);
}
