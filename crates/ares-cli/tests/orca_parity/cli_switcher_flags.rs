#![cfg(target_os = "linux")]

use std::{
    fs,
    io::{Cursor, Read, Write},
    path::{Path, PathBuf},
    process::{Command, Output},
};

use serde_json::{Value, json};

use crate::runner::{OrcaRunner, native_api_cli::NativeCase};

const TWO_HEADS: &[u8] =
    include_bytes!("../../../../tests/parity/bbl-type1-tower/h2c-0.6-two-heads.3mf");
const RIGHT_TPU: &[u8] =
    include_bytes!("../../../../tests/parity/bbl-type1-tower/h2c-0.8-right-tpu.3mf");
const PETG_ON_ZERO: &[u8] =
    include_bytes!("../../../../tests/parity/type1-petg-switcher/petg-on-zero.3mf");
const PLA_ON: &[u8] = include_bytes!("../../../../tests/parity/type1-petg-switcher/pla-on.3mf");

#[test]
fn two_heads_saved_switcher_flag_is_cleared_on_cli_slice() {
    compare(
        "cli-switch-two-heads-switcher-",
        TWO_HEADS,
        "has_filament_switcher",
        "1",
        true,
    );
}

#[test]
fn two_heads_saved_dynamic_map_flag_is_cleared_on_cli_slice() {
    compare(
        "cli-switch-two-heads-dynamic-",
        TWO_HEADS,
        "enable_filament_dynamic_map",
        "1",
        true,
    );
}

#[test]
fn two_heads_saved_switcher_flag_is_cleared_on_slice_zero() {
    compare(
        "cli-switch0-two-heads-switcher-",
        TWO_HEADS,
        "has_filament_switcher",
        "0",
        true,
    );
}

#[test]
fn two_heads_saved_dynamic_map_flag_is_cleared_on_slice_zero() {
    compare(
        "cli-switch0-two-heads-dynamic-",
        TWO_HEADS,
        "enable_filament_dynamic_map",
        "0",
        true,
    );
}

#[test]
fn right_tpu_saved_switcher_flag_is_cleared_on_cli_slice() {
    compare(
        "cli-switch-right-tpu-switcher-",
        RIGHT_TPU,
        "has_filament_switcher",
        "1",
        false,
    );
}

#[test]
fn right_tpu_saved_dynamic_map_flag_is_cleared_on_cli_slice() {
    compare(
        "cli-switch-right-tpu-dynamic-",
        RIGHT_TPU,
        "enable_filament_dynamic_map",
        "1",
        false,
    );
}

#[test]
fn right_tpu_saved_switcher_flag_is_cleared_on_slice_zero() {
    compare(
        "cli-switch0-right-tpu-switcher-",
        RIGHT_TPU,
        "has_filament_switcher",
        "0",
        false,
    );
}

#[test]
fn right_tpu_saved_dynamic_map_flag_is_cleared_on_slice_zero() {
    compare(
        "cli-switch0-right-tpu-dynamic-",
        RIGHT_TPU,
        "enable_filament_dynamic_map",
        "0",
        false,
    );
}

fn compare(label: &str, plain: &[u8], key: &str, slice: &str, explicit_x: bool) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        crate::native_environment::skipped("saved switcher flags need a Native oracle");
        return;
    };
    let saved = with_flag(plain, key);
    let (plain, saved) = if explicit_x {
        (with_explicit_x(plain), with_explicit_x(&saved))
    } else {
        (plain.to_vec(), saved)
    };
    let plain = plain.as_slice();
    let saved = saved.as_slice();
    let work = runner.work_dir();
    let (plain_output, plain_path) = direct_slice(work, &format!("{label}plain"), plain, slice);
    assert!(
        plain_output.status.success(),
        "{label}plain failed: {}",
        String::from_utf8_lossy(&plain_output.stderr)
    );
    let plain_gcode = read_gcode(plain_path);
    let (saved_output, saved_path) = direct_slice(work, &format!("{label}saved"), saved, slice);
    assert!(
        saved_output.status.success(),
        "{label}saved kept the saved flag: {}",
        String::from_utf8_lossy(&saved_output.stderr)
    );
    let saved_gcode = read_gcode(saved_path);
    assert!(saved_gcode.contains("; has_filament_switcher = 0\n"));
    assert!(saved_gcode.contains("; enable_filament_dynamic_map = 0\n"));
    assert_eq!(saved_gcode, plain_gcode);

    let native_saved = NativeCase::slice_live(&runner, saved, &format!("{label}native-saved-"));
    let native_plain = NativeCase::slice_live(&runner, plain, &format!("{label}native-plain-"));
    assert_eq!(
        without_generated_line(&native_saved.native),
        without_generated_line(&native_plain.native),
        "{label} Native kept the saved flag"
    );
    assert_eq!(
        without_generated_line(&saved_gcode),
        without_generated_line(&native_saved.native),
        "{label} saved full output"
    );
    assert_eq!(
        without_generated_line(&plain_gcode),
        without_generated_line(&native_plain.native),
        "{label} plain full output"
    );
}

fn direct_slice(work: &Path, label: &str, project: &[u8], slice: &str) -> (Output, PathBuf) {
    let dir = work.join(label);
    fs::create_dir(&dir).unwrap();
    let input = dir.join("input.3mf");
    fs::write(&input, project).unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_ares"))
        .args(["--slice", slice, "--outputdir", "out"])
        .arg(&input)
        .current_dir(&dir)
        .output()
        .unwrap();
    fs::write(dir.join("ares.stdout"), &output.stdout).unwrap();
    fs::write(dir.join("ares.stderr"), &output.stderr).unwrap();
    (output, dir.join("out/plate_1.gcode"))
}

fn read_gcode(path: PathBuf) -> String {
    String::from_utf8(fs::read(path).unwrap()).unwrap()
}

fn with_flag(project: &[u8], key: &str) -> Vec<u8> {
    rewrite_project(project, |member, bytes| {
        if member != "Metadata/project_settings.config" {
            return bytes;
        }
        let mut settings: Value = serde_json::from_slice(&bytes).unwrap();
        settings[key] = json!("1");
        serde_json::to_vec(&settings).unwrap()
    })
}

fn with_explicit_x(project: &[u8]) -> Vec<u8> {
    rewrite_project(project, |member, bytes| {
        if member != "Metadata/project_settings.config" {
            return bytes;
        }
        let mut settings: Value = serde_json::from_slice(&bytes).unwrap();
        let script = settings["change_filament_gcode"].as_str().unwrap();
        assert_eq!(
            script.matches("G1 Y265 F18000").count(),
            1,
            "expected exactly one unqualified final Y move"
        );
        settings["change_filament_gcode"] =
            json!(script.replacen("G1 Y265 F18000", "G1 X100 Y265 F18000", 1));
        serde_json::to_vec(&settings).unwrap()
    })
}

fn rewrite_project(input: &[u8], edit_member: impl Fn(&str, Vec<u8>) -> Vec<u8>) -> Vec<u8> {
    let mut reader = zip::ZipArchive::new(Cursor::new(input)).unwrap();
    let mut writer = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for index in 0..reader.len() {
        let mut member = reader.by_index(index).unwrap();
        let name = member.name().to_owned();
        let mut bytes = Vec::new();
        member.read_to_end(&mut bytes).unwrap();
        let bytes = edit_member(&name, bytes);
        writer
            .start_file(name, zip::write::SimpleFileOptions::default())
            .unwrap();
        writer.write_all(&bytes).unwrap();
    }
    writer.finish().unwrap().into_inner()
}

fn without_generated_line(gcode: &str) -> Vec<&str> {
    gcode
        .lines()
        .filter(|line| !line.starts_with("; generated by OrcaSlicer"))
        .collect()
}

#[test]
fn saved_switcher_flags_are_cleared_on_export_routes() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    for (label, project) in [("petg", PETG_ON_ZERO), ("pla", PLA_ON)] {
        for key in ["has_filament_switcher", "enable_filament_dynamic_map"] {
            let input = with_setting(project, key, "1");
            for (route, args, output) in export_routes() {
                compare_export(
                    &runner,
                    &format!("{label}-{key}-{route}"),
                    &input,
                    &args,
                    (output, key, "0"),
                );
            }
        }
    }
}

#[test]
fn cli_switcher_flag_overrides_saved_on_export_routes() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    for key in ["has_filament_switcher", "enable_filament_dynamic_map"] {
        let flag = format!("--{}=1", key.replace('_', "-"));
        let input = with_setting(PETG_ON_ZERO, key, "0");
        for (route, base_args, output) in export_routes() {
            let mut args = vec![flag.as_str()];
            args.extend(base_args);
            compare_export(
                &runner,
                &format!("cli-{key}-{route}"),
                &input,
                &args,
                (output, key, "1"),
            );
        }
    }
}

fn export_routes() -> [(&'static str, Vec<&'static str>, &'static str); 2] {
    [
        (
            "settings",
            vec!["--export-settings", "out/settings.json"],
            "out/settings.json",
        ),
        ("3mf", vec!["--export-3mf", "out/x.3mf"], "out/x.3mf"),
    ]
}

fn compare_export(
    runner: &OrcaRunner,
    label: &str,
    project: &[u8],
    args: &[&str],
    (output, key, expected): (&str, &str, &str),
) {
    let work = runner.work_dir().join(label);
    let native = run_export(runner.bin(), &work.join("native"), project, args, output);
    let ares = run_export(
        Path::new(env!("CARGO_BIN_EXE_ares")),
        &work.join("ares"),
        project,
        args,
        output,
    );
    assert_eq!(ares, native, "{label}: exported settings");
    assert_eq!(native[key], expected, "{label}: {key}");
    let other = if key == "has_filament_switcher" {
        "enable_filament_dynamic_map"
    } else {
        "has_filament_switcher"
    };
    assert_eq!(native[other], "0", "{label}: {other}");
}

fn run_export(bin: &Path, work: &Path, project: &[u8], args: &[&str], output: &str) -> Value {
    fs::create_dir_all(work.join("out")).unwrap();
    fs::create_dir(work.join("tmp")).unwrap();
    let input = work.join("input.3mf");
    fs::write(&input, project).unwrap();
    let appdir = crate::orca_job_appdir::job_appdir(work.join("app"));
    let result = crate::runner::native_command::output(
        Command::new(bin)
            .current_dir(work)
            .env("TMPDIR", work.join("tmp"))
            .env("ORCA_250_JOB_APPDIR", &appdir)
            .env("ORCA_JOB_APPDIR", &appdir)
            .args(["--debug", "0"])
            .args(args)
            .arg(&input),
    );
    fs::write(work.join("stdout"), &result.stdout).unwrap();
    fs::write(work.join("stderr"), &result.stderr).unwrap();
    assert_eq!(result.status.code(), Some(0), "{work:?}");
    let path = work.join(output);
    if path.extension().is_some_and(|extension| extension == "3mf") {
        let mut archive = zip::ZipArchive::new(fs::File::open(path).unwrap()).unwrap();
        let mut config = String::new();
        archive
            .by_name("Metadata/project_settings.config")
            .unwrap()
            .read_to_string(&mut config)
            .unwrap();
        serde_json::from_str(&config).unwrap()
    } else {
        serde_json::from_slice(&fs::read(path).unwrap()).unwrap()
    }
}

fn with_setting(project: &[u8], key: &str, value: &str) -> Vec<u8> {
    rewrite_project(project, |member, bytes| {
        if member != "Metadata/project_settings.config" {
            return bytes;
        }
        let mut settings: Value = serde_json::from_slice(&bytes).unwrap();
        settings[key] = json!(value);
        serde_json::to_vec(&settings).unwrap()
    })
}
