//! CLI mixed-filament gates (`OrcaSlicer.cpp:4229-4240,6680-6721`): exact
//! exit/stdout/stderr/result.json/output-dir parity with Native.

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
const THREE: &str = "tests/parity/mixed-filament-runtime/three-components-whole.3mf";
const ROOT: &str = "3D/3dmodel.model";
const SETTINGS: &str = "Metadata/project_settings.config";
const MODEL: &str = "Metadata/model_settings.config";

struct Outcome {
    code: Option<i32>,
    stdout: Vec<u8>,
    stderr: Vec<u8>,
    files: BTreeMap<String, Vec<u8>>,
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

fn mismatch(project: &[u8]) -> Vec<u8> {
    patch_settings(project, |settings| {
        settings.insert("filament_type".into(), json!(["PLA", "PETG", "PLA"]));
    })
}

fn type_match(project: &[u8]) -> Vec<u8> {
    patch_settings(project, |_| {})
}

fn unused_mismatch(project: &[u8]) -> Vec<u8> {
    let patched = mismatch(project);
    rewrite(&patched, |name, bytes| match name {
        MODEL => String::from_utf8(bytes)
            .unwrap()
            .replace(
                "<metadata key=\"extruder\" value=\"3\"/>",
                "<metadata key=\"extruder\" value=\"1\"/>",
            )
            .into_bytes(),
        _ => bytes,
    })
}

fn no_own_slot(project: &[u8], trim_group: bool) -> Vec<u8> {
    patch_settings(project, move |settings| {
        settings.insert(
            "filament_settings_id".into(),
            json!(["Bambu PLA Basic @BBL X1C", "Bambu PLA Basic @BBL X1C"]),
        );
        settings.insert("filament_mixed_components".into(), json!(["", "", "1,2"]));
        if trim_group {
            let group = settings["inherits_group"].as_array().unwrap()[..4].to_vec();
            settings.insert("inherits_group".into(), Value::Array(group));
        }
    })
}

fn second_plate_broken(project: &[u8]) -> Vec<u8> {
    let patched = mismatch(project);
    rewrite(&patched, |name, bytes| match name {
        ROOT => {
            let mut model = String::from_utf8(bytes).unwrap();
            let item = "  <item objectid=\"2\" p:UUID=\"00000002-b1ec-4553-aec9-835e5b724bb4\" transform=\"1 0 0 0 1 0 0 0 1 128 134 5\" printable=\"1\" auto_drop=\"1\"/>";
            assert!(model.contains(item));
            model = model.replace(
                item,
                &format!(
                    "{item}\n  <item objectid=\"4\" p:UUID=\"00000004-b1ec-4553-aec9-835e5b724bb4\" transform=\"1 0 0 0 1 0 0 0 1 384 134 5\" printable=\"1\" auto_drop=\"1\"/>"
                ),
            );
            model.into_bytes()
        }
        MODEL => {
            let mut settings = String::from_utf8(bytes).unwrap();
            settings = settings.replace(
                "<metadata key=\"extruder\" value=\"3\"/>",
                "<metadata key=\"extruder\" value=\"1\"/>",
            );
            let start = settings.find("  <object id=\"2\">").unwrap();
            let end = settings[start..].find("</object>").unwrap() + start + "</object>".len();
            let second = settings[start..end]
                .replace("id=\"2\"", "id=\"4\"")
                .replace("cube0.stl", "cube1.stl")
                .replace("value=\"1\"/>\n    <part", "value=\"3\"/>\n    <part")
                .replace("id=\"1\"", "id=\"3\"");
            settings.insert_str(settings.find("  <plate>").unwrap(), &format!("{second}\n"));
            let plate = "  <plate>\n    <metadata key=\"plater_id\" value=\"2\"/>\n    <metadata key=\"plater_name\" value=\"\"/>\n    <metadata key=\"locked\" value=\"false\"/>\n    <metadata key=\"filament_map_mode\" value=\"Auto For Flush\"/>\n    <metadata key=\"gcode_file\" value=\"\"/>\n    <model_instance>\n      <metadata key=\"object_id\" value=\"4\"/>\n      <metadata key=\"instance_id\" value=\"0\"/>\n      <metadata key=\"identify_id\" value=\"46\"/>\n    </model_instance>\n  </plate>\n";
            settings = settings.replace(
                "  </plate>\n  <assemble>",
                &format!("  </plate>\n{plate}  <assemble>"),
            );
            settings.into_bytes()
        }
        _ => bytes,
    })
}

fn two_tpu_and_mixed(project: &[u8]) -> Vec<u8> {
    patch_settings(project, |settings| {
        settings.insert("filament_type".into(), json!(["TPU", "TPU", "PLA", "PLA"]));
    })
}

fn run(binary: &Path, root: &Path, lane: &str, input: &Path, slice: &str) -> Outcome {
    let work = root.join(lane);
    fs::create_dir_all(work.join("out")).unwrap();
    let output = crate::runner::native_command::output(
        Command::new(binary)
            .current_dir(&work)
            .arg("--debug")
            .arg("0")
            .arg("--slice")
            .arg(slice)
            .arg("--outputdir")
            .arg("out")
            .arg(input),
    );
    let mut files = BTreeMap::new();
    for entry in fs::read_dir(work.join("out")).unwrap() {
        let path = entry.unwrap().path();
        files.insert(
            path.file_name().unwrap().to_string_lossy().into_owned(),
            fs::read(&path).unwrap(),
        );
    }
    Outcome {
        code: output.status.code(),
        stdout: output.stdout,
        stderr: output.stderr,
        files,
    }
}

fn verify(
    runner: &OrcaRunner,
    label: &str,
    project: Vec<u8>,
    slice: &str,
    expected_code: Option<i32>,
) {
    let root = tempfile::Builder::new()
        .prefix("mixed-cli-gates-")
        .tempdir_in(crate::artifacts::root_from_env().unwrap())
        .unwrap()
        .keep();
    let input = root.join(format!("{label}.3mf"));
    fs::write(&input, &project).unwrap();
    let native = run(runner.bin(), &root, "native", &input, slice);
    assert_eq!(
        native.code,
        expected_code,
        "{label}: native {}",
        String::from_utf8_lossy(&native.stderr)
    );
    let ares = run(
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
        ares.files.keys().collect::<Vec<_>>(),
        native.files.keys().collect::<Vec<_>>(),
        "{label}: output files {root:?}"
    );
    for (name, expected) in &native.files {
        let actual = &ares.files[name];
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

fn fixture(path: &str) -> Vec<u8> {
    fs::read(repo_root().join(path)).unwrap()
}

#[test]
fn mixed_type_mismatch_matches_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    verify(
        &runner,
        "type-mismatch",
        mismatch(&fixture(FIXED)),
        "1",
        Some(187),
    );
}

#[test]
fn mixed_type_match_control_matches_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    verify(
        &runner,
        "type-match",
        type_match(&fixture(FIXED)),
        "1",
        Some(0),
    );
}

#[test]
fn unused_mixed_mismatch_control_matches_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    verify(
        &runner,
        "unused-mismatch",
        unused_mismatch(&fixture(FIXED)),
        "1",
        Some(0),
    );
}

#[test]
fn mixed_no_own_slot_matches_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    verify(
        &runner,
        "no-own-slot",
        no_own_slot(&fixture(FIXED), true),
        "1",
        Some(187),
    );
}

#[test]
fn mixed_no_own_slot_inherits_group_warning_matches_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    verify(
        &runner,
        "no-own-slot-warn",
        no_own_slot(&fixture(FIXED), false),
        "1",
        Some(187),
    );
}

#[test]
fn mixed_second_plate_broken_prechecks_like_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    verify(
        &runner,
        "two-plates",
        second_plate_broken(&fixture(FIXED)),
        "0",
        Some(187),
    );
}

#[test]
fn two_tpus_and_mixed_mismatch_keeps_gate_order_like_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    verify(
        &runner,
        "two-tpu-mixed",
        two_tpu_and_mixed(&fixture(THREE)),
        "1",
        Some(187),
    );
}
