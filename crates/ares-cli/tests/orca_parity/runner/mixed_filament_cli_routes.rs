//! Mixed-filament gate ordering, load routes and the general
//! `inherits_group` warning (`OrcaSlicer.cpp:1854,4229-4240,6680-6721`).

use std::{
    collections::BTreeMap,
    fs,
    io::{Cursor, Read, Write},
    path::Path,
    process::Command,
};

use serde_json::{Value, json};

use super::{OrcaRunner, repo_root};
use crate::{
    golden::compare_ordered_bytes_generator_only, native_wall_clock::result_comparison_bytes,
};

const FIXED: &str = "tests/parity/mixed-filament-runtime/fixed-whole.3mf";
const H2C: &str = "tests/parity/h2c-static-flush-mixed-slot/active-mixed.3mf";
const SETTINGS: &str = "Metadata/project_settings.config";
const MODEL: &str = "Metadata/model_settings.config";
const STL_FIXTURES: &str = "tests/parity/direct-stl-process-compatibility";

struct Outcome {
    code: Option<i32>,
    stdout: Vec<u8>,
    stderr: Vec<u8>,
    out_files: BTreeMap<String, Vec<u8>>,
    result: Option<Vec<u8>>,
}

fn rewrite(project: &[u8], mut mutate: impl FnMut(&str, Vec<u8>) -> Vec<u8>) -> Vec<u8> {
    let mut archive = zip::ZipArchive::new(Cursor::new(project)).unwrap();
    let mut output = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for index in 0..archive.len() {
        let mut member = archive.by_index(index).unwrap();
        let options =
            zip::write::SimpleFileOptions::default().compression_method(member.compression());
        if member.is_dir() {
            output.add_directory(member.name(), options).unwrap();
            continue;
        }
        let mut bytes = Vec::new();
        member.read_to_end(&mut bytes).unwrap();
        let bytes = mutate(member.name(), bytes);
        output.start_file(member.name(), options).unwrap();
        output.write_all(&bytes).unwrap();
    }
    output.finish().unwrap().into_inner()
}

fn patch_settings(project: &[u8], edit: impl Fn(&mut serde_json::Map<String, Value>)) -> Vec<u8> {
    let mut edit = Some(edit);
    rewrite(project, |name, bytes| {
        if name != SETTINGS {
            return bytes;
        }
        let mut value: Value = serde_json::from_slice(&bytes).unwrap();
        value["enable_mixed_color_sublayer"] = json!("1");
        if let Some(edit) = edit.take() {
            edit(value.as_object_mut().unwrap());
        }
        serde_json::to_vec(&value).unwrap()
    })
}

fn fixture(path: &str) -> Vec<u8> {
    fs::read(repo_root().join(path)).unwrap()
}

fn warning_only(project: &[u8]) -> Vec<u8> {
    patch_settings(project, |settings| {
        let group = settings["inherits_group"].as_array().unwrap();
        let mut padded = group.clone();
        padded.push(group.last().unwrap().clone());
        settings.insert("inherits_group".into(), Value::Array(padded));
    })
}

fn dual_both_fail(project: &[u8]) -> Vec<u8> {
    let patched = patch_settings(project, |settings| {
        settings.insert("filament_type".into(), json!(["PLA", "PETG", "PLA"]));
        settings.insert("filament_printable".into(), json!(["2", "2", "2"]));
    });
    rewrite(&patched, |name, bytes| match name {
        MODEL => String::from_utf8(bytes)
            .unwrap()
            .replace(
                "<metadata key=\"filament_map_mode\" value=\"Auto For Flush\"/>",
                "<metadata key=\"filament_map_mode\" value=\"Manual\"/>",
            )
            .into_bytes(),
        _ => bytes,
    })
}

fn no_own_slot(project: &[u8]) -> Vec<u8> {
    patch_settings(project, |settings| {
        settings.insert(
            "filament_settings_id".into(),
            json!(["Bambu PLA Basic @BBL X1C", "Bambu PLA Basic @BBL X1C"]),
        );
        settings.insert("filament_mixed_components".into(), json!(["", "", "1,2"]));
        let group = settings["inherits_group"].as_array().unwrap()[..4].to_vec();
        settings.insert("inherits_group".into(), Value::Array(group));
    })
}

fn work_root() -> std::path::PathBuf {
    tempfile::Builder::new()
        .prefix("mixed-cli-routes-")
        .tempdir_in(crate::artifacts::root_from_env().unwrap())
        .unwrap()
        .keep()
}

fn collect_out(work: &Path) -> BTreeMap<String, Vec<u8>> {
    let mut files = BTreeMap::new();
    for entry in fs::read_dir(work.join("out")).unwrap() {
        let path = entry.unwrap().path();
        files.insert(
            path.file_name().unwrap().to_string_lossy().into_owned(),
            fs::read(&path).unwrap(),
        );
    }
    files
}

fn run_slice(binary: &Path, root: &Path, lane: &str, input: &Path, slice: &str) -> Outcome {
    let work = root.join(lane);
    fs::create_dir_all(work.join("out")).unwrap();
    let output = crate::runner::native_command::output(
        Command::new(binary)
            .current_dir(&work)
            .args(["--debug", "0", "--slice", slice, "--outputdir", "out"])
            .arg(input),
    );
    Outcome {
        code: output.status.code(),
        stdout: output.stdout,
        stderr: output.stderr,
        out_files: collect_out(&work),
        result: None,
    }
}

fn verify_slice(
    runner: &OrcaRunner,
    label: &str,
    project: Vec<u8>,
    slice: &str,
    code: Option<i32>,
) {
    let root = work_root();
    let input = root.join(format!("{label}.3mf"));
    fs::write(&input, &project).unwrap();
    let native = run_slice(runner.bin(), &root, "native", &input, slice);
    assert_eq!(
        native.code,
        code,
        "{label}: native {}",
        String::from_utf8_lossy(&native.stderr)
    );
    let ares = run_slice(
        Path::new(env!("CARGO_BIN_EXE_ares")),
        &root,
        "ares",
        &input,
        slice,
    );
    assert_eq!(ares.code, native.code, "{label}: {root:?}");
    assert_eq!(ares.stdout, native.stdout, "{label}: stdout {root:?}");
    assert_eq!(ares.stderr, native.stderr, "{label}: stderr {root:?}");
    assert_eq!(
        ares.out_files.keys().collect::<Vec<_>>(),
        native.out_files.keys().collect::<Vec<_>>(),
        "{label}: output files {root:?}"
    );
    for (name, expected) in &native.out_files {
        let actual = &ares.out_files[name];
        if name == "result.json" {
            assert_eq!(
                result_comparison_bytes(actual),
                result_comparison_bytes(expected),
                "{label}: result.json {root:?}"
            );
        } else {
            compare_ordered_bytes_generator_only(expected, actual)
                .unwrap_or_else(|error| panic!("{label}: {name}: {root:?}: {error}"));
        }
    }
}

fn run_export(binary: &Path, root: &Path, lane: &str, input: &Path, args: &[&str]) -> Outcome {
    let work = root.join(lane);
    fs::create_dir_all(work.join("out")).unwrap();
    let output = crate::runner::native_command::output(
        Command::new(binary)
            .current_dir(&work)
            .args(["--debug", "0"])
            .args(args)
            .arg(input),
    );
    let result = fs::read(work.join("result.json")).ok();
    Outcome {
        code: output.status.code(),
        stdout: output.stdout,
        stderr: output.stderr,
        out_files: collect_out(&work),
        result,
    }
}

fn verify_export(runner: &OrcaRunner, label: &str, project: Vec<u8>, args: &[&str]) {
    let root = work_root();
    let input = root.join(format!("{label}.3mf"));
    fs::write(&input, &project).unwrap();
    let native = run_export(runner.bin(), &root, "native", &input, args);
    assert_eq!(native.code, Some(187), "{label}: native");
    let ares = run_export(
        Path::new(env!("CARGO_BIN_EXE_ares")),
        &root,
        "ares",
        &input,
        args,
    );
    assert_eq!(ares.code, native.code, "{label}: {root:?}");
    assert_eq!(ares.stdout, native.stdout, "{label}: stdout {root:?}");
    assert_eq!(ares.stderr, native.stderr, "{label}: stderr {root:?}");
    assert_eq!(
        ares.out_files.keys().collect::<Vec<_>>(),
        native.out_files.keys().collect::<Vec<_>>(),
        "{label}: output files {root:?}"
    );
    assert_eq!(
        result_comparison_bytes(&ares.result.unwrap()),
        result_comparison_bytes(&native.result.unwrap()),
        "{label}: result.json {root:?}"
    );
}

fn run_stl(binary: &Path, root: &Path, lane: &str) -> Outcome {
    let work = root.join(lane);
    fs::create_dir_all(work.join("out")).unwrap();
    for name in [
        "machine.json",
        "process.json",
        "filament.json",
        "cube10.stl",
    ] {
        fs::copy(repo_root().join(STL_FIXTURES).join(name), work.join(name)).unwrap();
    }
    let mut process: Value =
        serde_json::from_slice(&fs::read(work.join("process.json")).unwrap()).unwrap();
    let map = process.as_object_mut().unwrap();
    map.insert("filament_is_mixed".into(), json!(["0", "0", "1"]));
    map.insert("filament_mixed_components".into(), json!(["", "", "1,2"]));
    map.insert(
        "filament_mixed_sublayer_ratios".into(),
        json!(["", "", "1,1"]),
    );
    let process_path = work.join("process_orphan.json");
    fs::write(&process_path, serde_json::to_vec(&process).unwrap()).unwrap();
    let settings = format!(
        "{};{}",
        work.join("machine.json").display(),
        process_path.display()
    );
    let output = crate::runner::native_command::output(
        Command::new(binary)
            .current_dir(&work)
            .args([
                "--debug",
                "0",
                "--slice",
                "0",
                "--arrange",
                "0",
                "--outputdir",
                "out",
            ])
            .args(["--load-settings", &settings])
            .args([
                "--load-filaments",
                work.join("filament.json").to_str().unwrap(),
            ])
            .arg(work.join("cube10.stl")),
    );
    Outcome {
        code: output.status.code(),
        stdout: output.stdout,
        stderr: output.stderr,
        out_files: collect_out(&work),
        result: None,
    }
}

#[test]
fn mixed_before_unprintable_extruder_map_like_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    verify_slice(
        &runner,
        "dual-both-fail",
        dual_both_fail(&fixture(H2C)),
        "1",
        Some(187),
    );
}

#[test]
fn inherits_group_warning_prints_without_error_like_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    verify_slice(
        &runner,
        "warning-only",
        warning_only(&fixture(FIXED)),
        "1",
        Some(0),
    );
}

#[test]
fn mixed_no_own_slot_rejects_export_3mf_like_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    verify_export(
        &runner,
        "export-3mf",
        no_own_slot(&fixture(FIXED)),
        &["--export-3mf", "out/exported.3mf"],
    );
}

#[test]
fn mixed_no_own_slot_rejects_export_settings_like_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    verify_export(
        &runner,
        "export-settings",
        no_own_slot(&fixture(FIXED)),
        &["--export-settings", "out/settings.json"],
    );
}

#[test]
fn mixed_orphan_slot_rejects_direct_stl_like_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = work_root();
    let native = run_stl(runner.bin(), &root, "native");
    assert_eq!(native.code, Some(187), "native stl");
    let ares = run_stl(Path::new(env!("CARGO_BIN_EXE_ares")), &root, "ares");
    assert_eq!(ares.code, native.code, "{root:?}");
    assert_eq!(ares.stdout, native.stdout, "stdout {root:?}");
    assert_eq!(ares.stderr, native.stderr, "stderr {root:?}");
    assert_eq!(
        ares.out_files.keys().collect::<Vec<_>>(),
        native.out_files.keys().collect::<Vec<_>>(),
        "output files {root:?}"
    );
    assert_eq!(
        result_comparison_bytes(&ares.out_files["result.json"]),
        result_comparison_bytes(&native.out_files["result.json"]),
        "result.json {root:?}"
    );
}
