//! Saved-project process defaults and retained filament refresh
//! (`OrcaSlicer.cpp:2779-2818,3167-3200`).
#![cfg(target_os = "linux")]

use std::{
    fs,
    io::{Cursor, Read, Write},
    path::{Path, PathBuf},
    process::Command,
};

use serde_json::{Value, json};

use crate::{
    artifacts, golden::compare_ordered_bytes_generator_only,
    native_wall_clock::result_comparison_bytes, runner::OrcaRunner,
};

const CAT: &[u8] = include_bytes!("../../../../tests/parity/bbl-type1-tower/two-categories.3mf");
const MACHINE: &[u8] =
    include_bytes!("../../../../tests/parity/cli-saved-project-family/machine.json");
const CORE_ONE: &[u8] =
    include_bytes!("../../../../tests/parity/flush-volumes-matrix-cli/core-one-single-pla.3mf");
const PROCESS: &[u8] =
    include_bytes!("../../../../tests/parity/direct-stl-process-compatibility/process.json");

#[test]
fn saved_project_process_preset_completes_color_penetration_defaults() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let input = rewrite(CAT, |settings| {
        settings.as_object_mut().unwrap().remove("inherits_group");
    });
    let mut machine: Value = serde_json::from_slice(MACHINE).unwrap();
    machine["name"] = json!("Loose Ender 3 0.4 nozzle");
    machine["from"] = json!("system");
    let machine = serde_json::to_vec(&machine).unwrap();
    for (route, args) in [
        ("slice", &["--slice", "1", "--outputdir", "out"][..]),
        (
            "settings",
            &["--export-settings", "out/s.json", "--outputdir", "out"][..],
        ),
    ] {
        let native = run_entry(
            runner.bin(),
            &runner
                .work_dir()
                .join(format!("penetration-{route}-native")),
            (&input, &machine, args),
        );
        let ares_work = tempdir(&format!("penetration-{route}-ares"));
        let ares = run_entry(
            Path::new(env!("CARGO_BIN_EXE_ares")),
            &ares_work,
            (&input, &machine, args),
        );
        let keys = [
            ("bottom_color_penetration_layers", "3"),
            ("top_color_penetration_layers", "5"),
        ];
        for (key, expected) in keys {
            let native_value = native.get(key).cloned();
            let ares_value = ares.get(key).cloned();
            assert_eq!(ares_value, native_value, "{route}: {key}");
            assert_eq!(native_value, Some(json!(expected)), "{route}: Native {key}");
        }
    }
}

#[test]
fn saved_project_process_preset_completes_defaults_and_refreshes_retained_filaments() {
    let input = rewrite(CORE_ONE, |settings| {
        for key in [
            "compatible_machine_expression_group",
            "compatible_process_expression_group",
            "pellet_flow_coefficient",
            "filament_long_retractions_when_cut",
            "filament_retract_after_wipe",
            "filament_retract_length_toolchange",
            "filament_retract_lift_above",
            "filament_retract_lift_below",
            "filament_retract_lift_enforce",
            "filament_retract_restart_extra_toolchange",
            "filament_retraction_distances_when_cut",
        ] {
            settings.as_object_mut().unwrap().remove(key);
        }
        settings["printer_settings_id"] = json!("Second Machine");
        settings["print_settings_id"] = json!("0.20mm SPEED @CORE One 0.4(auto)");
        settings["print_compatible_printers"] =
            json!(["Prusa CORE One 0.4 nozzle", "Second Machine"]);
        settings["different_settings_to_system"] =
            json!(["compatible_printers;enable_prime_tower", "", ""]);
        settings["enable_prime_tower"] = json!("0");
    });
    let process = ["--load-settings", "../process.json"];
    compare_process_route(
        "process-export",
        &input,
        &[&process[..], &["--export-3mf", "o.3mf"]].concat(),
    );
    compare_process_route(
        "process-slice",
        &input,
        &[&process[..], &["--slice", "1"]].concat(),
    );
}

/// `OrcaSlicer.cpp:3626-3635`: a project from before variant names still keeps its own filament
/// values when the preset is refreshed.
#[test]
fn project_without_variant_names_keeps_its_filament_values() {
    let input = rewrite(CORE_ONE, |settings| {
        for key in ["filament_extruder_variant", "filament_self_index"] {
            settings.as_object_mut().unwrap().remove(key);
        }
        settings["nozzle_temperature"] = json!(["221"]);
        settings["fan_max_speed"] = json!(["91"]);
    });
    compare_process_route("no-variant-names", &input, &["--export-3mf", "o.3mf"]);
}

#[test]
fn uptodate_export_drops_compatible_printers_from_process_column() {
    compare_uptodate_columns("export", &["--uptodate", "--export-3mf", "o.3mf"]);
}

#[test]
fn uptodate_slice_drops_compatible_printers_from_process_column() {
    compare_uptodate_columns("slice", &["--uptodate", "--slice", "1"]);
}

/// `--uptodate` without a new process drops `compatible_printers` from the
/// process column and moves the last key into its place
/// (`OrcaSlicer.cpp:3348-3365`).
fn compare_uptodate_columns(route: &str, args: &[&str]) {
    for (label, column, process) in [
        ("first", "compatible_printers;enable_prime_tower", None),
        (
            "swapped",
            "brim_width;compatible_printers;enable_prime_tower;wall_loops",
            None,
        ),
        (
            "last",
            "wall_loops;enable_prime_tower;compatible_printers",
            None,
        ),
        ("only", "compatible_printers", None),
        (
            "unnamed",
            "compatible_printers;enable_prime_tower",
            Some(""),
        ),
    ] {
        let input = rewrite(CORE_ONE, |settings| {
            settings["different_settings_to_system"] = json!([column, "", ""]);
            if let Some(process) = process {
                settings["print_settings_id"] = json!(process);
            }
        });
        compare_process_route(&format!("uptodate-{route}-{label}"), &input, args);
    }
}

fn compare_process_route(label: &str, input: &[u8], route: &[&str]) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = tempdir(&format!("loose-preset-export-{label}"));
    let input_path = root.join("input.3mf");
    fs::write(&input_path, input).unwrap();
    fs::write(root.join("process.json"), PROCESS).unwrap();
    let args = ["--debug", "0", "--outputdir", "out"]
        .into_iter()
        .chain(route.iter().copied())
        .chain([input_path.to_str().unwrap()])
        .collect::<Vec<_>>();
    let run = |bin: &Path, engine: &str| -> PathBuf {
        let cwd = root.join(engine);
        fs::create_dir_all(cwd.join("out")).unwrap();
        let output = crate::runner::native_command::output(
            Command::new(bin)
                .current_dir(&cwd)
                .args(&args)
                .env_remove("DISPLAY")
                .env_remove("WAYLAND_DISPLAY"),
        );
        fs::write(cwd.join("exit"), format!("{:?}\n", output.status.code())).unwrap();
        fs::write(cwd.join("stdout"), &output.stdout).unwrap();
        fs::write(cwd.join("stderr"), &output.stderr).unwrap();
        cwd
    };
    let native = run(runner.bin(), "native");
    let ares = run(Path::new(env!("CARGO_BIN_EXE_ares")), "ares");
    let context = format!("{label}; {root:?}");
    for engine in [&native, &ares] {
        assert_eq!(
            fs::read_to_string(engine.join("exit")).unwrap(),
            "Some(0)\n",
            "exit: {context}"
        );
    }
    for channel in ["stdout", "stderr"] {
        assert_eq!(
            fs::read(native.join(channel)).unwrap(),
            fs::read(ares.join(channel)).unwrap(),
            "{channel}: {context}"
        );
    }
    let inventory = |cwd: &Path| {
        let mut files = Vec::new();
        for entry in fs::read_dir(cwd.join("out")).unwrap() {
            files.push(entry.unwrap().file_name().to_string_lossy().into_owned());
        }
        files.sort_unstable();
        files
    };
    assert_eq!(inventory(&native), inventory(&ares), "inventory: {context}");
    let native_report = fs::read(native.join("out/result.json")).ok();
    let ares_report = fs::read(ares.join("out/result.json")).ok();
    match (native_report, ares_report) {
        (Some(native), Some(ares)) => assert_eq!(
            result_comparison_bytes(&ares),
            result_comparison_bytes(&native),
            "result.json: {context}"
        ),
        (None, None) => {}
        _ => panic!("result.json presence mismatch: {context}"),
    }
    let native_3mf = fs::read(native.join("out/o.3mf")).ok();
    let ares_3mf = fs::read(ares.join("out/o.3mf")).ok();
    match (native_3mf, ares_3mf) {
        (Some(native), Some(ares)) => {
            let native = project_settings(&native);
            let ares = project_settings(&ares);
            assert_eq!(ares, native, "project_settings.config: {context}");
        }
        (None, None) => {}
        _ => panic!("3mf presence mismatch: {context}"),
    }
    let native_gcode = fs::read(native.join("out/plate_1.gcode")).ok();
    let ares_gcode = fs::read(ares.join("out/plate_1.gcode")).ok();
    match (native_gcode, ares_gcode) {
        (Some(native), Some(ares)) => {
            compare_ordered_bytes_generator_only(&native, &ares)
                .unwrap_or_else(|error| panic!("gcode: {context}: {error}"));
        }
        (None, None) => {}
        _ => panic!("gcode presence mismatch: {context}"),
    }
}

fn run_entry(bin: &Path, work: &Path, (input, machine, args): (&[u8], &[u8], &[&str])) -> Value {
    fs::create_dir_all(work.join("out")).unwrap();
    let input_path = work.join("input.3mf");
    let machine_path = work.join("machine.json");
    fs::write(&input_path, input).unwrap();
    fs::write(&machine_path, machine).unwrap();
    let output = crate::runner::native_command::output(
        Command::new(bin)
            .current_dir(work)
            .env_remove("DISPLAY")
            .env_remove("WAYLAND_DISPLAY")
            .args(["--debug", "0"])
            .args(args)
            .args(["--load-settings", "machine.json"])
            .arg(&input_path),
    );
    assert_eq!(
        output.status.code(),
        Some(0),
        "{work:?}: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    if work.join("out/s.json").exists() {
        serde_json::from_slice(&fs::read(work.join("out/s.json")).unwrap()).unwrap()
    } else {
        let gcode = fs::read_to_string(work.join("out/plate_1.gcode")).unwrap();
        let mut map = serde_json::Map::new();
        for line in gcode.lines() {
            if let Some(rest) = line.strip_prefix("; ")
                && let Some((key, value)) = rest.split_once(" = ")
            {
                map.entry(key.to_owned()).or_insert_with(|| json!(value));
            }
        }
        Value::Object(map)
    }
}

fn tempdir(prefix: &str) -> PathBuf {
    tempfile::Builder::new()
        .prefix(&format!("saved-process-defaults-{prefix}-"))
        .tempdir_in(artifacts::root_from_env().unwrap())
        .unwrap()
        .keep()
}

fn rewrite(base: &[u8], mut edit: impl FnMut(&mut Value)) -> Vec<u8> {
    let mut archive = zip::ZipArchive::new(Cursor::new(base)).unwrap();
    let mut writer = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for index in 0..archive.len() {
        let mut entry = archive.by_index(index).unwrap();
        let name = entry.name().to_owned();
        let mut bytes = Vec::new();
        entry.read_to_end(&mut bytes).unwrap();
        if name == "Metadata/project_settings.config" {
            let mut settings: Value = serde_json::from_slice(&bytes).unwrap();
            edit(&mut settings);
            bytes = serde_json::to_vec(&settings).unwrap();
        }
        writer
            .start_file(name, zip::write::SimpleFileOptions::default())
            .unwrap();
        writer.write_all(&bytes).unwrap();
    }
    writer.finish().unwrap().into_inner()
}

fn project_settings(archive: &[u8]) -> Value {
    let mut archive = zip::ZipArchive::new(Cursor::new(archive)).unwrap();
    let mut bytes = Vec::new();
    archive
        .by_name("Metadata/project_settings.config")
        .unwrap()
        .read_to_end(&mut bytes)
        .unwrap();
    serde_json::from_slice(&bytes).unwrap()
}
