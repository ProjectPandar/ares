use std::{
    collections::VecDeque,
    fs,
    io::{Cursor, Read, Write},
    path::{Path, PathBuf},
    process::{Command, Output},
};

use serde_json::{Value, json};

use crate::{
    golden,
    runner::{OrcaRunner, native_api_cli::NativeCase},
};

const TWO_HEADS: &[u8] =
    include_bytes!("../../../../tests/parity/bbl-type1-tower/h2c-0.6-two-heads.3mf");
const RIGHT_TPU: &[u8] =
    include_bytes!("../../../../tests/parity/bbl-type1-tower/h2c-0.8-right-tpu.3mf");

#[test]
fn two_heads_saved_switcher_flag_is_cleared_on_cli_slice() {
    compare(
        "cli-switch-two-heads-switcher-",
        TWO_HEADS,
        "has_filament_switcher",
        "1",
    );
}

#[test]
fn two_heads_saved_dynamic_map_flag_is_cleared_on_cli_slice() {
    compare(
        "cli-switch-two-heads-dynamic-",
        TWO_HEADS,
        "enable_filament_dynamic_map",
        "1",
    );
}

#[test]
fn two_heads_saved_switcher_flag_is_cleared_on_slice_zero() {
    compare(
        "cli-switch0-two-heads-switcher-",
        TWO_HEADS,
        "has_filament_switcher",
        "0",
    );
}

#[test]
fn two_heads_saved_dynamic_map_flag_is_cleared_on_slice_zero() {
    compare(
        "cli-switch0-two-heads-dynamic-",
        TWO_HEADS,
        "enable_filament_dynamic_map",
        "0",
    );
}

#[test]
fn right_tpu_saved_switcher_flag_is_cleared_on_cli_slice() {
    compare(
        "cli-switch-right-tpu-switcher-",
        RIGHT_TPU,
        "has_filament_switcher",
        "1",
    );
}

#[test]
fn right_tpu_saved_dynamic_map_flag_is_cleared_on_cli_slice() {
    compare(
        "cli-switch-right-tpu-dynamic-",
        RIGHT_TPU,
        "enable_filament_dynamic_map",
        "1",
    );
}

#[test]
fn right_tpu_saved_switcher_flag_is_cleared_on_slice_zero() {
    compare(
        "cli-switch0-right-tpu-switcher-",
        RIGHT_TPU,
        "has_filament_switcher",
        "0",
    );
}

#[test]
fn right_tpu_saved_dynamic_map_flag_is_cleared_on_slice_zero() {
    compare(
        "cli-switch0-right-tpu-dynamic-",
        RIGHT_TPU,
        "enable_filament_dynamic_map",
        "0",
    );
}

fn compare(label: &str, plain: &[u8], key: &str, slice: &str) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        crate::native_environment::skipped("saved switcher flags need a Native oracle");
        return;
    };
    let plain = with_explicit_toolchange_x(plain);
    let saved = with_flag(&plain, key);
    let work = runner.work_dir();
    let (plain_output, plain_path) = direct_slice(work, &format!("{label}plain"), &plain, slice);
    assert!(
        plain_output.status.success(),
        "{label}plain failed: {}",
        String::from_utf8_lossy(&plain_output.stderr)
    );
    let plain_gcode = read_gcode(plain_path);
    let (saved_output, saved_path) = direct_slice(work, &format!("{label}saved"), &saved, slice);
    assert!(
        saved_output.status.success(),
        "{label}saved kept the saved flag: {}",
        String::from_utf8_lossy(&saved_output.stderr)
    );
    let saved_gcode = read_gcode(saved_path);
    assert!(saved_gcode.contains("; has_filament_switcher = 0\n"));
    assert!(saved_gcode.contains("; enable_filament_dynamic_map = 0\n"));
    assert_eq!(saved_gcode, plain_gcode);

    let native_saved = NativeCase::slice_live(&runner, &saved, &format!("{label}native-saved-"));
    let native_plain = NativeCase::slice_live(&runner, &plain, &format!("{label}native-plain-"));
    assert_eq!(
        without_generated_line(&native_saved.native),
        without_generated_line(&native_plain.native),
        "{label} Native kept the saved flag"
    );
    // The edited copy must differ from Native exactly as the plain copy
    // does: no fuzzy allowance, the whole line difference is compared.
    assert_eq!(
        line_difference(&saved_gcode, &native_saved.native),
        line_difference(&plain_gcode, &native_plain.native),
        "{label} saved-vs-Native difference changed"
    );
    assert_eq!(
        line_difference(&native_saved.native, &saved_gcode),
        line_difference(&native_plain.native, &plain_gcode),
        "{label} Native-vs-saved difference changed"
    );
    golden::compare_ordered_bytes_generator_only(
        native_plain.native.as_bytes(),
        plain_gcode.as_bytes(),
    )
    .unwrap_or_else(|error| panic!("{label} plain complete output: {error}"));
    golden::compare_ordered_bytes_generator_only(
        native_saved.native.as_bytes(),
        saved_gcode.as_bytes(),
    )
    .unwrap_or_else(|error| panic!("{label} saved complete output: {error}"));
}

fn with_explicit_toolchange_x(project: &[u8]) -> Vec<u8> {
    rewrite_project(project, |member, bytes| {
        if member != "Metadata/project_settings.config" {
            return bytes;
        }
        let mut settings: Value = serde_json::from_slice(&bytes).unwrap();
        let template = settings["change_filament_gcode"].as_str().unwrap();
        let last = "G1 Z{max_layer_z + 3.0} F3000";
        assert_eq!(template.matches(last).count(), 1);
        settings["change_filament_gcode"] =
            json!(template.replace(last, "G1 X100 Z{max_layer_z + 3.0} F3000"));
        serde_json::to_vec(&settings).unwrap()
    })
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

/// Lines of `first` left over after cancelling against `second`, in
/// order of first appearance. The `; generated by` line is dropped.
fn line_difference(first: &str, second: &str) -> Vec<String> {
    let mut pool: VecDeque<&str> = without_generated_line(second).into_iter().collect();
    let mut only = Vec::new();
    for line in without_generated_line(first) {
        if let Some(position) = pool.iter().position(|candidate| *candidate == line) {
            pool.remove(position);
        } else {
            only.push(line.to_owned());
        }
    }
    only
}
