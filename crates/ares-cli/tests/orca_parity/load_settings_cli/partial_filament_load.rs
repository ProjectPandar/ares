//! Partial `--load-filaments` overlays on two-filament saved 3MF projects
//! (`OrcaSlicer.cpp:3562-3570,3742-3769`, `PrintConfig.cpp:11402-11428`,
//! `Config.hpp:451-469,542-581,698-717`).

use std::{
    fs,
    io::{Cursor, Read, Write},
    path::{Path, PathBuf},
    process::{Command, Output},
};

use serde_json::{Value, json};
use zip::{ZipArchive, ZipWriter, write::SimpleFileOptions};

use super::preset_files;
use crate::{
    artifacts, golden,
    runner::{OrcaRunner, native_command, repo_root},
};

fn run_native(command: &mut Command, root: &Path, label: &str) -> Output {
    if native_command::is_native(Path::new(command.get_program())) {
        let capture = root.with_file_name(format!(
            "{}.{label}.oracle",
            root.file_name().unwrap().to_string_lossy()
        ));
        native_command::run(command, &capture)
    } else {
        command.output().unwrap()
    }
}

fn edit_project_settings(src: &Path, dst: &Path, edit: impl Fn(&mut Value)) {
    let bytes = fs::read(src).unwrap();
    let mut archive = ZipArchive::new(Cursor::new(bytes)).unwrap();
    let mut out = Cursor::new(Vec::new());
    {
        let mut writer = ZipWriter::new(&mut out);
        for index in 0..archive.len() {
            let mut entry = archive.by_index(index).unwrap();
            let name = entry.name().to_owned();
            let mut data = Vec::new();
            entry.read_to_end(&mut data).unwrap();
            if name == "Metadata/project_settings.config" {
                let mut config: Value = serde_json::from_slice(&data).unwrap();
                edit(&mut config);
                data = serde_json::to_vec(&config).unwrap();
            }
            writer
                .start_file(name, SimpleFileOptions::default())
                .unwrap();
            writer.write_all(&data).unwrap();
        }
        writer.finish().unwrap();
    }
    fs::write(dst, out.into_inner()).unwrap();
}

fn custom_h2d_filament(root: &Path, name: &str, two_variants: bool) -> PathBuf {
    let presets = preset_files(root, "BBL", "Bambu Lab H2D 0.4 nozzle");
    let mut doc: Value = serde_json::from_str(&fs::read_to_string(&presets[2]).unwrap()).unwrap();
    doc["name"] = json!(name);
    if two_variants {
        doc["filament_extruder_variant"] =
            json!(["Direct Drive Standard", "Direct Drive High Flow"]);
        doc["nozzle_temperature"] = json!(["220", "225"]);
        doc["nozzle_temperature_initial_layer"] = json!(["220", "225"]);
        doc["filament_pre_cooling_temperature"] = json!(["180", "180"]);
        doc["filament_pre_cooling_temperature_nc"] = json!(["180", "180"]);
        doc["filament_preheat_temperature_delta"] = json!(["25", "25"]);
        doc["filament_retract_length_nc"] = json!(["14", "14"]);
        doc["filament_long_retractions_when_cut"] = json!(["nil", "nil"]);
    } else {
        doc["filament_pre_cooling_temperature"] = json!(["180"]);
        doc["filament_pre_cooling_temperature_nc"] = json!(["180"]);
        doc["filament_preheat_temperature_delta"] = json!(["25"]);
        doc["filament_retract_length_nc"] = json!(["14"]);
        doc["filament_long_retractions_when_cut"] = json!(["nil"]);
    }
    let path = root.join(format!("{name}.json"));
    fs::write(&path, serde_json::to_vec_pretty(&doc).unwrap()).unwrap();
    path
}

fn compare_plate_one(
    runner: &OrcaRunner,
    root: &Path,
    label: &str,
    args: &[&str],
    assert_native: impl FnOnce(&str),
) {
    let native_dir = root.join(format!("native-{label}"));
    let ares_dir = root.join(format!("ares-{label}"));
    fs::create_dir(&native_dir).unwrap();
    fs::create_dir(&ares_dir).unwrap();

    let mut native_cmd = Command::new(runner.bin());
    native_cmd
        .current_dir(root)
        .args(["--outputdir"])
        .arg(&native_dir)
        .args(args);
    let native_out = run_native(&mut native_cmd, root, &format!("native-{label}"));
    assert!(
        native_out.status.success(),
        "native {label} failed in {}: {}",
        root.display(),
        String::from_utf8_lossy(&native_out.stderr)
    );

    let ares_out = Command::new(env!("CARGO_BIN_EXE_ares"))
        .current_dir(root)
        .args(["--outputdir"])
        .arg(&ares_dir)
        .args(args)
        .output()
        .unwrap();
    assert!(
        ares_out.status.success(),
        "ares {label} failed in {}: {}",
        root.display(),
        String::from_utf8_lossy(&ares_out.stderr)
    );

    let native_gcode = fs::read_to_string(native_dir.join("plate_1.gcode")).unwrap();
    let ares_gcode = fs::read_to_string(ares_dir.join("plate_1.gcode")).unwrap();
    assert_native(&native_gcode);
    if let Err(diff) =
        golden::compare_ordered_bytes_generator_only(native_gcode.as_bytes(), ares_gcode.as_bytes())
    {
        panic!(
            "{label} complete G-code mismatch in {}: {diff}",
            root.display()
        );
    }
}

#[test]
fn partial_slot_zero_on_four_variant_saved_project_keeps_slot_two_defaults() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = tempfile::Builder::new()
        .prefix("partial-filament-slot0-4v-")
        .tempdir_in(artifacts::root_from_env().unwrap())
        .unwrap()
        .keep();
    let presets = preset_files(&root, "BBL", "Bambu Lab X1 Carbon 0.4 nozzle");
    let settings = format!("{};{}", presets[0], presets[1]);
    let project = repo_root().join("tests/parity/mm-flush-into-infill-labels/base.3mf");
    compare_plate_one(
        &runner,
        &root,
        "base-slot0",
        &[
            "--load-settings",
            &settings,
            "--load-filaments",
            &presets[2],
            "--slice",
            "1",
            project.to_str().unwrap(),
        ],
        |native| {
            assert!(
                native.contains("; filament_retract_length_nc = 14,10\n"),
                "Native must preserve PrintConfigDef default 10 for unloaded slot 2"
            );
        },
    );
}

#[test]
fn partial_slot_zero_on_h2d_four_variant_project_keeps_unloaded_slot_defaults() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = tempfile::Builder::new()
        .prefix("partial-filament-h2d-slot0-")
        .tempdir_in(artifacts::root_from_env().unwrap())
        .unwrap()
        .keep();
    let filament = custom_h2d_filament(&root, "custom-h2d-1v", false);
    let project = root.join("h2d-4v-missing.3mf");
    edit_project_settings(
        &repo_root().join("tests/parity/type1-cross-head-precool-cap/h2d-precool-180.3mf"),
        &project,
        |cfg| {
            cfg["filament_settings_id"] = json!(["Custom PLA 1", "Custom PLA 2"]);
            cfg["filament_self_index"] = json!(["1", "1", "2", "2"]);
            cfg["filament_extruder_variant"] = json!([
                "Direct Drive Standard",
                "Direct Drive High Flow",
                "Direct Drive Standard",
                "Direct Drive High Flow"
            ]);
            for key in [
                "filament_pre_cooling_temperature",
                "filament_pre_cooling_temperature_nc",
                "filament_preheat_temperature_delta",
                "filament_retract_length_nc",
                "filament_long_retractions_when_cut",
            ] {
                cfg.as_object_mut().unwrap().remove(key);
            }
            cfg["nozzle_temperature"] = json!(["210", "235"]);
            cfg["nozzle_temperature_initial_layer"] = json!(["210", "235"]);
        },
    );
    compare_plate_one(
        &runner,
        &root,
        "h2d-slot0",
        &[
            "--load-filaments",
            filament.to_str().unwrap(),
            "--allow-mix-temp",
            "--slice",
            "1",
            project.to_str().unwrap(),
        ],
        |native| {
            for expected in [
                "; filament_long_retractions_when_cut = nil,0\n",
                "; filament_pre_cooling_temperature = 180,0\n",
                "; filament_pre_cooling_temperature_nc = 180,0\n",
                "; filament_preheat_temperature_delta = 25,0\n",
                "; filament_retract_length_nc = 14,10\n",
            ] {
                assert!(native.contains(expected), "Native must emit {expected:?}");
            }
        },
    );
}

#[test]
fn sparse_slot_one_on_h2d_keeps_slot_zero_defaults_without_spurious_precool() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = tempfile::Builder::new()
        .prefix("partial-filament-h2d-slot1-")
        .tempdir_in(artifacts::root_from_env().unwrap())
        .unwrap()
        .keep();
    let filament_2v = custom_h2d_filament(&root, "custom-h2d-2v", true);
    let filament_1v = custom_h2d_filament(&root, "custom-h2d-1v", false);
    let source = repo_root().join("tests/parity/type1-cross-head-precool-cap/h2d-precool-180.3mf");

    for (label, four_variants, filament) in [
        ("two-variant", false, &filament_1v),
        ("four-variant", true, &filament_2v),
    ] {
        let project = root.join(format!("{label}.3mf"));
        edit_project_settings(&source, &project, |cfg| {
            cfg["filament_settings_id"] = json!(["Custom PLA 1", "Custom PLA 2"]);
            if four_variants {
                cfg["filament_self_index"] = json!(["1", "1", "2", "2"]);
                cfg["filament_extruder_variant"] = json!([
                    "Direct Drive Standard",
                    "Direct Drive High Flow",
                    "Direct Drive Standard",
                    "Direct Drive High Flow"
                ]);
                cfg["nozzle_temperature"] = json!(["210", "235"]);
                cfg["nozzle_temperature_initial_layer"] = json!(["210", "235"]);
            }
            for key in [
                "filament_pre_cooling_temperature",
                "filament_pre_cooling_temperature_nc",
                "filament_preheat_temperature_delta",
                "filament_retract_length_nc",
                "filament_long_retractions_when_cut",
            ] {
                cfg.as_object_mut().unwrap().remove(key);
            }
        });
        let sparse_list = format!(";{}", filament.display());
        compare_plate_one(
            &runner,
            &root,
            label,
            &[
                "--load-filaments",
                &sparse_list,
                "--allow-mix-temp",
                "--slice",
                "1",
                project.to_str().unwrap(),
            ],
            |native| {
                assert!(
                    !native.contains("Multi extruder pre cooling in post extrusion"),
                    "Native must keep slot 0 pre-cooling at default 0 ({label})"
                );
                for expected in [
                    "; filament_long_retractions_when_cut = 0,nil\n",
                    "; filament_pre_cooling_temperature = 0,180\n",
                    "; filament_pre_cooling_temperature_nc = 0,180\n",
                    "; filament_preheat_temperature_delta = 0,25\n",
                    "; filament_retract_length_nc = 10,14\n",
                ] {
                    assert!(
                        native.contains(expected),
                        "Native must emit {expected:?} ({label})"
                    );
                }
            },
        );
    }
}

#[test]
fn sparse_slot_one_absent_non_variant_key_uses_definition_default() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = tempfile::Builder::new()
        .prefix("partial-filament-nonvariant-slot1-")
        .tempdir_in(artifacts::root_from_env().unwrap())
        .unwrap()
        .keep();
    let filament = custom_h2d_filament(&root, "custom-h2d-nv", false);
    let project = root.join("h2d-nv-missing.3mf");
    edit_project_settings(
        &repo_root().join("tests/parity/type1-cross-head-precool-cap/h2d-precool-180.3mf"),
        &project,
        |cfg| {
            cfg["filament_settings_id"] = json!(["Custom PLA 1", "Custom PLA 2"]);
            for key in [
                "chamber_temperature",
                "filament_cost",
                "filament_density",
                "idle_temperature",
            ] {
                cfg.as_object_mut().unwrap().remove(key);
            }
        },
    );
    let sparse_list = format!(";{}", filament.display());
    compare_plate_one(
        &runner,
        &root,
        "nv-slot1",
        &[
            "--load-filaments",
            &sparse_list,
            "--allow-mix-temp",
            "--slice",
            "1",
            project.to_str().unwrap(),
        ],
        |native| {
            assert!(
                native.contains("; chamber_temperature = 0,0\n")
                    || native.contains("; filament_density = "),
                "Native must slice with PrintConfigDef default for unloaded slot 0"
            );
        },
    );
}
