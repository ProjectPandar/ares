use std::{fs, path::Path, process::Command};

use serde_json::{Value, json};
use zip::{ZipWriter, write::SimpleFileOptions};

use super::export_3mf::{archive_members, synthetic_3mf};
use crate::OrcaRunner;

#[path = "export_3mf_saved_presets/plain_model_arrange.rs"]
mod plain_model_arrange;

const SAVED_PROJECT: &[u8] =
    include_bytes!("../../../../tests/parity/interface-shells/two-region-prism.3mf");

#[test]
fn saved_project_without_project_settings_config_matches_native() {
    compare_rewritten_saved_project(
        "missing-project-settings",
        SAVED_PROJECT,
        |members| members.retain(|(name, _)| name != "Metadata/project_settings.config"),
        &[],
        true,
    );
}

#[test]
fn saved_project_without_printable_area_and_loaded_machine_matches_native() {
    let machine = crate::runner::repo_root()
        .join("OrcaSlicer/resources/profiles/Creality/machine/Creality Ender-3 V3 0.4 nozzle.json");
    compare_rewritten_saved_project(
        "missing-printable-area",
        SAVED_PROJECT,
        |members| {
            for (name, bytes) in members.iter_mut() {
                if name == "Metadata/project_settings.config" {
                    let mut config: Value = serde_json::from_slice(bytes).unwrap();
                    config.as_object_mut().unwrap().remove("printable_area");
                    *bytes = serde_json::to_vec(&config).unwrap();
                }
            }
        },
        &["--load-settings", machine.to_str().unwrap()],
        false,
    );
}

fn compare_rewritten_saved_project(
    name: &str,
    source: &[u8],
    edit: impl FnOnce(&mut Vec<(String, Vec<u8>)>),
    extra_args: &[&str],
    compare_export_3mf: bool,
) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let work = runner.work_dir();
    let mut members = archive_members_bytes(source);
    edit(&mut members);
    let project = work.join(format!("{name}.3mf"));
    write_archive(&project, members);
    let run = |side: &str, binary: &Path, args: &[&str]| {
        let cwd = work.join(side);
        fs::create_dir_all(cwd.join("out")).unwrap();
        let result = crate::runner::native_command::output(
            Command::new(binary)
                .current_dir(&cwd)
                .env_remove("DISPLAY")
                .env_remove("WAYLAND_DISPLAY")
                .args(args)
                .arg(&project),
        );
        (cwd, result)
    };
    let modes: &[&str] = if compare_export_3mf {
        &["settings", "3mf"]
    } else {
        &["settings"]
    };
    for &mode in modes {
        let suffix = format!("{name}-{mode}");
        let (native_cwd, native) = run(
            &format!("native-{suffix}"),
            runner.bin().as_path(),
            &mode_args(mode, extra_args),
        );
        let (ares_cwd, ares) = run(
            &format!("ares-{suffix}"),
            Path::new(env!("CARGO_BIN_EXE_ares")),
            &mode_args(mode, extra_args),
        );
        assert_eq!(native.status.code(), Some(0), "{suffix}: {work:?}");
        assert_eq!(
            ares.status.code(),
            native.status.code(),
            "{suffix}: {work:?}"
        );
        assert_eq!(ares.stdout, native.stdout, "{suffix}: {work:?}");
        assert_eq!(ares.stderr, native.stderr, "{suffix}: {work:?}");
        assert_eq!(
            crate::native_wall_clock::result_comparison_bytes(
                &fs::read(ares_cwd.join("result.json")).unwrap()
            ),
            crate::native_wall_clock::result_comparison_bytes(
                &fs::read(native_cwd.join("result.json")).unwrap()
            ),
            "result.json differs: {suffix}: {work:?}"
        );
        if mode == "settings" {
            assert_eq!(
                fs::read(ares_cwd.join("out/settings.json")).unwrap(),
                fs::read(native_cwd.join("out/settings.json")).unwrap(),
                "settings differ: {suffix}: {work:?}"
            );
        } else {
            let native_members =
                archive_members_bytes(&fs::read(native_cwd.join("out/export.3mf")).unwrap());
            let ares_members =
                archive_members_bytes(&fs::read(ares_cwd.join("out/export.3mf")).unwrap());
            for member in ["Metadata/project_settings.config", "3D/3dmodel.model"] {
                assert_eq!(
                    ares_members.iter().find(|(name, _)| name == member),
                    native_members.iter().find(|(name, _)| name == member),
                    "{member} differs: {suffix}: {work:?}"
                );
            }
        }
    }
}

fn mode_args<'a>(mode: &str, extra: &'a [&'a str]) -> Vec<&'a str> {
    match mode {
        "settings" => {
            let mut args = vec!["--debug", "0", "--export-settings", "out/settings.json"];
            args.extend_from_slice(extra);
            args
        }
        "3mf" => {
            let mut args = vec!["--debug", "0", "--export-3mf", "out/export.3mf"];
            args.extend_from_slice(extra);
            args
        }
        _ => unreachable!(),
    }
}

fn archive_members_bytes(bytes: &[u8]) -> Vec<(String, Vec<u8>)> {
    let mut archive = zip::ZipArchive::new(std::io::Cursor::new(bytes)).unwrap();
    (0..archive.len())
        .map(|index| {
            let mut file = archive.by_index(index).unwrap();
            (file.name().to_owned(), {
                let mut data = Vec::new();
                std::io::Read::read_to_end(&mut file, &mut data).unwrap();
                data
            })
        })
        .collect()
}

fn write_archive(path: &Path, members: Vec<(String, Vec<u8>)>) {
    let mut archive = ZipWriter::new(fs::File::create(path).unwrap());
    for (name, bytes) in members {
        archive
            .start_file(name, SimpleFileOptions::default())
            .unwrap();
        std::io::Write::write_all(&mut archive, &bytes).unwrap();
    }
    archive.finish().unwrap();
}

#[test]
fn export_3mf_replaces_presets_in_saved_bbl_project() {
    export_with_explicit_presets(true);
}

#[test]
fn export_3mf_replaces_presets_in_saved_non_bbl_project() {
    export_with_explicit_presets(false);
}

#[cfg(target_os = "linux")]
#[test]
fn unsliced_saved_project_export_rejects_out_of_range_extruder_height() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let work = runner.work_dir();
    fs::write(work.join("mesh.3mf"), synthetic_3mf()).unwrap();
    write_presets(work, "0.2", "200");
    export(runner.bin(), work, "mesh.3mf", "initial.3mf");
    let project = work.join("saved.3mf");
    let mut archive = ZipWriter::new(fs::File::create(&project).unwrap());
    for (name, mut bytes) in archive_members(&work.join("initial.3mf")) {
        if name == "Metadata/project_settings.config" {
            let mut config: Value = serde_json::from_slice(&bytes).unwrap();
            config["extruder_printable_height"] = json!(["2100"]);
            bytes = serde_json::to_vec(&config).unwrap();
        }
        archive
            .start_file(name, SimpleFileOptions::default())
            .unwrap();
        std::io::Write::write_all(&mut archive, &bytes).unwrap();
    }
    archive.finish().unwrap();

    for (side, binary) in [
        ("native", runner.bin().as_path()),
        ("ares", Path::new(env!("CARGO_BIN_EXE_ares"))),
    ] {
        let cwd = work.join(side);
        fs::create_dir(&cwd).unwrap();
        let run = crate::runner::native_command::output(
            Command::new(binary)
                .current_dir(&cwd)
                .env_remove("DISPLAY")
                .env_remove("WAYLAND_DISPLAY")
                .args(["--export-3mf", "export.3mf"])
                .arg(&project),
        );
        fs::write(cwd.join("stdout"), &run.stdout).unwrap();
        fs::write(cwd.join("stderr"), &run.stderr).unwrap();
        assert_eq!(run.status.code(), Some(238), "{side} at {cwd:?}");
        assert_eq!(
            run.stderr,
            b"Param values in 3mf/config error: \nextruder_printable_height: 2100 not in range [0, 1000]\n",
            "{side} at {cwd:?}"
        );
        let result: Value =
            serde_json::from_slice(&fs::read(cwd.join("result.json")).unwrap()).unwrap();
        assert_eq!(result["return_code"], -18, "{side} at {cwd:?}");
        assert_eq!(
            result["error_string"], "Invalid parameter value(s) included in the 3mf file.",
            "{side} at {cwd:?}"
        );
        assert!(!cwd.join("export.3mf").exists(), "{side} at {cwd:?}");
    }
}

fn export_with_explicit_presets(bbl: bool) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let work = runner.work_dir();
    let ares = Path::new(env!("CARGO_BIN_EXE_ares"));
    fs::write(work.join("mesh.3mf"), synthetic_3mf()).unwrap();
    write_presets(work, "0.2", "200");
    export(runner.bin(), work, "mesh.3mf", "initial.3mf");
    let mut saved = ZipWriter::new(fs::File::create(work.join("saved.3mf")).unwrap());
    for (name, mut bytes) in archive_members(&work.join("initial.3mf")) {
        if !bbl && name == "3D/3dmodel.model" {
            bytes = String::from_utf8(bytes)
                .unwrap()
                .split_inclusive('\n')
                .filter(|line| {
                    !line.contains("name=\"Application\"") && !line.contains("name=\"OrcaSlicer\"")
                })
                .collect::<String>()
                .into_bytes();
        }
        saved
            .start_file(name, SimpleFileOptions::default())
            .unwrap();
        std::io::Write::write_all(&mut saved, &bytes).unwrap();
    }
    saved.finish().unwrap();

    write_presets(work, "0.24", "216");
    export(runner.bin(), work, "saved.3mf", "export.3mf");
    fs::rename(work.join("export.3mf"), work.join("native.3mf")).unwrap();
    let expected = archive_members(&work.join("native.3mf"));
    let settings = expected
        .iter()
        .find(|(name, _)| name == "Metadata/project_settings.config")
        .unwrap();
    let settings: Value = serde_json::from_slice(&settings.1).unwrap();
    assert_eq!(settings["layer_height"], "0.24");
    assert_eq!(settings["nozzle_temperature"], json!(["216"]));
    assert!(
        !expected
            .iter()
            .any(|(name, _)| name == "Metadata/plate_1.json")
    );

    export(ares, work, "saved.3mf", "export.3mf");
    let actual = archive_members(&work.join("export.3mf"));
    assert_eq!(expected.len(), actual.len(), "{work:?}");
    // There is only one split model member, so relative object order cannot vary.
    for ((name, expected_bytes), (actual_name, actual_bytes)) in expected.iter().zip(actual) {
        assert_eq!(name, &actual_name, "{work:?}");
        assert!(
            expected_bytes == &actual_bytes,
            "{name} differs in {work:?}"
        );
    }
    fs::rename(work.join("export.3mf"), work.join("ares.3mf")).unwrap();
    export(ares, work, "saved.3mf", "export.3mf");
    assert!(fs::read(work.join("ares.3mf")).unwrap() == fs::read(work.join("export.3mf")).unwrap());
}

fn export(bin: &Path, dir: &Path, input: &str, output: &str) {
    let result = crate::runner::native_command::output(
        Command::new(bin)
            .current_dir(dir)
            .env_remove("DISPLAY")
            .env_remove("WAYLAND_DISPLAY")
            .args([
                "--arrange",
                "0",
                "--orient",
                "0",
                "--load-settings",
                "machine.json;process.json",
                "--load-filaments",
                "filament.json",
                "--export-3mf",
                output,
                input,
            ]),
    );
    assert!(
        result.status.success(),
        "{bin:?} failed in {dir:?}: {}",
        String::from_utf8_lossy(&result.stderr)
    );
}

fn write_presets(dir: &Path, height: &str, temperature: &str) {
    for (kind, mut preset) in [
        (
            "machine",
            json!({
                "name": "Synthetic single nozzle", "printer_technology": "FFF",
                "nozzle_diameter": ["0.4"], "printer_extruder_id": ["1"],
                "printer_extruder_variant": ["Direct Drive Standard"],
                "printable_area": ["0x0", "200x0", "200x200", "0x200"],
                "printable_height": "200", "layer_change_gcode": "G92 E0"
            }),
        ),
        (
            "process",
            json!({
                "name": "Synthetic walls", "compatible_printers": ["Synthetic single nozzle"],
                "initial_layer_print_height": "0.2", "layer_height": height,
                "bottom_shell_layers": "0", "top_shell_layers": "0",
                "enable_prime_tower": "0", "sparse_infill_density": "0%"
            }),
        ),
        (
            "filament",
            json!({
                "name": "Synthetic PLA", "filament_id": "SYNTH_PLA", "filament_diameter": ["1.75"],
                "filament_is_support": ["0"], "filament_extruder_variant": ["Direct Drive Standard"],
                "nozzle_temperature": [temperature]
            }),
        ),
    ] {
        preset["from"] = json!("system");
        preset["type"] = json!(kind);
        preset["instantiation"] = json!("true");
        fs::write(
            dir.join(format!("{kind}.json")),
            serde_json::to_vec(&preset).unwrap(),
        )
        .unwrap();
    }
}
