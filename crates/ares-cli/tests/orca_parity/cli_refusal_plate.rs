//! Plate-number refusal order: the signed CLI selector is checked after
//! preset, filament, bed, config, downward and transform refusals
//! (`OrcaSlicer.cpp:5354-5362`; `:2042,5291-5299` in v2.5.0).
#![cfg(target_os = "linux")]

use std::{
    fs,
    io::{Cursor, Read, Write},
    path::{Path, PathBuf},
    process::{Command, Output},
};

use serde_json::{Value, json};
use zip::{ZipArchive, ZipWriter, write::SimpleFileOptions};

use crate::{OrcaRunner, artifacts, native_wall_clock::result_comparison_bytes, runner::repo_root};

const X1C: &str = "tests/parity/adaptive-cubic-bodies/x1c-stock.3mf";
const MIX: &str = "tests/parity/mixed-filament-runtime/fixed-whole.3mf";
const COMPAT: &str = "tests/parity/validation/cli-exit/process-not-compatible.3mf";
const COMPAT17: &str = "tests/parity/validation/cli-exit/compat17/process-not-compatible.3mf";
const STL: &str = "tests/parity/cube10.stl";

fn patched(source: &Path, mut edit: impl FnMut(&mut Value)) -> Vec<u8> {
    let mut input = ZipArchive::new(Cursor::new(fs::read(source).unwrap())).unwrap();
    let mut output = ZipWriter::new(Cursor::new(Vec::new()));
    for index in 0..input.len() {
        let mut file = input.by_index(index).unwrap();
        let name = file.name().to_owned();
        let mut bytes = Vec::new();
        file.read_to_end(&mut bytes).unwrap();
        if name == "Metadata/project_settings.config" {
            let mut config: Value = serde_json::from_slice(&bytes).unwrap();
            edit(&mut config);
            bytes = serde_json::to_vec(&config).unwrap();
        }
        output
            .start_file(name, SimpleFileOptions::default())
            .unwrap();
        output.write_all(&bytes).unwrap();
    }
    output.finish().unwrap().into_inner()
}

fn run_side(base: &Path, side: &str, bin: &Path, args: &[&str], model: &str) -> (Output, PathBuf) {
    let cwd = base.join(side);
    let tmp = cwd.join("tmp");
    let appdir = artifacts::root_from_env().unwrap().join("orca-app-250");
    fs::create_dir_all(&tmp).unwrap();
    fs::create_dir_all(cwd.join("out")).unwrap();
    let output = Command::new(bin)
        .current_dir(&cwd)
        .env("TMPDIR", &tmp)
        .env_remove("DISPLAY")
        .env_remove("WAYLAND_DISPLAY")
        .env("ORCA_250_JOB_APPDIR", &appdir)
        .env("ORCA_JOB_APPDIR", &appdir)
        .arg("--outputdir")
        .arg("out")
        .args(args)
        .arg(model)
        .output()
        .unwrap();
    (output, cwd)
}

fn normalize(bytes: &[u8], cwd: &Path, base: &Path) -> String {
    let text = String::from_utf8_lossy(bytes)
        .replace(&cwd.display().to_string(), "<cwd>")
        .replace(&base.display().to_string(), "<base>");
    let mut out = String::new();
    for line in text.split_inclusive('\n') {
        if let Some((prefix, rest)) = line.split_once("setting file: ")
            && let Some((_, tail)) = rest.split_once("/resources/")
        {
            out.push_str(prefix);
            out.push_str("setting file: <install>/resources/");
            out.push_str(tail);
        } else {
            out.push_str(line);
        }
    }
    out
}

fn compare_case(
    runner: &OrcaRunner,
    case: &str,
    model: &str,
    args: &[&str],
    expected: i32,
    setup: impl Fn(&Path),
) {
    let dir = tempfile::Builder::new()
        .prefix(&format!("cli-plate-{case}-"))
        .tempdir_in(artifacts::root_from_env().unwrap())
        .unwrap();
    let base = dir.path();
    for side in ["native", "ares"] {
        let cwd = base.join(side);
        fs::create_dir(&cwd).unwrap();
        setup(&cwd);
    }
    let (native, native_dir) = run_side(base, "native", runner.bin(), args, model);
    assert_eq!(
        native.status.code(),
        Some(expected),
        "Native {case} stderr: {}",
        String::from_utf8_lossy(&native.stderr)
    );
    let (ares, ares_dir) = run_side(
        base,
        "ares",
        Path::new(env!("CARGO_BIN_EXE_ares")),
        args,
        model,
    );
    assert_eq!(
        ares.status.code(),
        native.status.code(),
        "Ares {case} exit code differed; stderr: {}",
        String::from_utf8_lossy(&ares.stderr)
    );
    assert_eq!(
        normalize(&ares.stdout, &ares_dir, base),
        normalize(&native.stdout, &native_dir, base),
        "{case}: stdout mismatch"
    );
    assert_eq!(
        normalize(&ares.stderr, &ares_dir, base),
        normalize(&native.stderr, &native_dir, base),
        "{case}: stderr mismatch"
    );
    for name in ["result.json", "00000.log", "diag.log"] {
        let leaf = if name == "result.json" {
            "out/result.json"
        } else {
            name
        };
        let native_path = native_dir.join(leaf);
        let ares_path = ares_dir.join(leaf);
        assert_eq!(
            ares_path.exists(),
            native_path.exists(),
            "{case}: {name} existence"
        );
        if !native_path.exists() {
            continue;
        }
        let (native_bytes, ares_bytes) = (
            fs::read(&native_path).unwrap(),
            fs::read(&ares_path).unwrap(),
        );
        if name == "result.json" {
            assert_eq!(
                result_comparison_bytes(&ares_bytes),
                result_comparison_bytes(&native_bytes),
                "{case}: result.json mismatch"
            );
        } else {
            assert_eq!(
                normalize(&ares_bytes, &ares_dir, base),
                normalize(&native_bytes, &native_dir, base),
                "{case}: {name} mismatch"
            );
        }
    }
}

fn write_project(cwd: &Path, project: &[u8]) {
    fs::write(cwd.join("model.3mf"), project).unwrap();
}

fn patched_project(cwd: &Path, source: &str, edit: impl FnMut(&mut Value)) {
    write_project(cwd, &patched(&repo_root().join(source), edit));
}

fn mix_orphan(cwd: &Path) {
    patched_project(cwd, MIX, |config| {
        config["filament_settings_id"] =
            json!(["Bambu PLA Basic @BBL X1C", "Bambu PLA Basic @BBL X1C"]);
        config["enable_mixed_color_sublayer"] = Value::String("1".into());
        config["filament_mixed_components"] = json!(["", "", "1,2"]);
        if let Some(groups) = config["inherits_group"].as_array() {
            let kept = groups[..groups.len().min(4)].to_vec();
            config["inherits_group"] = Value::Array(kept);
        }
    });
}

fn retained_bed(cwd: &Path) {
    super::super::cli_uptodate_refresh::project(cwd);
    let path = cwd.join("machine.json");
    let mut machine: Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
    machine["printable_area"] = json!(["0x0", "249x0", "249x209", "0x209"]);
    machine["printable_height"] = json!("209");
    fs::write(path, serde_json::to_vec(&machine).unwrap()).unwrap();
    fs::copy(cwd.join("retained.3mf"), cwd.join("model.3mf")).unwrap();
}

#[test]
fn plate_number_is_checked_after_earlier_refusals() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    compare_case(
        &runner,
        "process-compatibility",
        "model.3mf",
        &["--slice", "2"],
        239,
        |cwd| write_project(cwd, &fs::read(repo_root().join(COMPAT)).unwrap()),
    );
    compare_case(
        &runner,
        "compat17-process-compatibility",
        "model.3mf",
        &["--slice", "2"],
        239,
        |cwd| write_project(cwd, &fs::read(repo_root().join(COMPAT17)).unwrap()),
    );
    compare_case(
        &runner,
        "bed-printable-size",
        "model.3mf",
        &[
            "--uptodate",
            "--uptodate-settings",
            "machine.json;process.json",
            "--uptodate-filaments",
            "filament.json",
            "--slice",
            "9",
        ],
        233,
        retained_bed,
    );
    compare_case(
        &runner,
        "mixed-filament",
        "model.3mf",
        &["--slice", "9"],
        187,
        mix_orphan,
    );
    compare_case(
        &runner,
        "invalid-values",
        "model.3mf",
        &["--slice", "9"],
        238,
        |cwd| {
            patched_project(cwd, X1C, |config| {
                config["layer_height"] = Value::String("0".into());
            });
        },
    );
    compare_case(
        &runner,
        "repetitions",
        "model.3mf",
        &["--slice", "9", "--repetitions", "2"],
        254,
        |cwd| write_project(cwd, &fs::read(repo_root().join(X1C)).unwrap()),
    );
    compare_case(
        &runner,
        "scale",
        "model.3mf",
        &["--slice", "9", "--scale", "0"],
        254,
        |cwd| write_project(cwd, &fs::read(repo_root().join(X1C)).unwrap()),
    );
    compare_case(
        &runner,
        "assemble-clone",
        "model.3mf",
        &["--slice", "9", "--assemble", "--clone-objects", "2"],
        254,
        |cwd| write_project(cwd, &fs::read(repo_root().join(X1C)).unwrap()),
    );
    compare_case(
        &runner,
        "new-machine",
        "model.3mf",
        &[
            "--load-settings",
            "machine-different-name.json;process-compatible-excluding.json",
            "--load-filaments",
            "filament-generic-pla.json",
            "--slice",
            "9",
        ],
        240,
        |cwd| {
            write_project(cwd, &fs::read(repo_root().join(X1C)).unwrap());
            for name in [
                "machine-different-name.json",
                "process-compatible-excluding.json",
                "filament-generic-pla.json",
            ] {
                fs::copy(
                    repo_root()
                        .join("tests/parity/validation/cli-exit/compat17")
                        .join(name),
                    cwd.join(name),
                )
                .unwrap();
            }
        },
    );
    compare_case(
        &runner,
        "ground-point-miss",
        "model.3mf",
        &["--slice", "9", "--ground-face-point", "1000,1000,1000"],
        254,
        |cwd| write_project(cwd, &fs::read(repo_root().join(X1C)).unwrap()),
    );
    compare_case(
        &runner,
        "negative-process",
        "model.3mf",
        &["--slice", "-1"],
        239,
        |cwd| write_project(cwd, &fs::read(repo_root().join(COMPAT)).unwrap()),
    );
    compare_case(
        &runner,
        "negative-plate",
        "model.3mf",
        &["--slice", "-1"],
        254,
        |cwd| write_project(cwd, &fs::read(repo_root().join(X1C)).unwrap()),
    );
    compare_case(
        &runner,
        "stl-slice2",
        "model.stl",
        &["--slice", "2"],
        0,
        |cwd| {
            fs::copy(repo_root().join(STL), cwd.join("model.stl")).unwrap();
        },
    );
}
