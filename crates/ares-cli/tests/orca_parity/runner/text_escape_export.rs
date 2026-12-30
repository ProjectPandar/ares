#![cfg(target_os = "linux")]

use crate::runner::native_command::Command;
use std::{
    collections::BTreeMap,
    fs,
    io::{Cursor, Read, Write},
    path::{Path, PathBuf},
};

use serde_json::{Value, json};

use super::OrcaRunner;
use crate::{golden::compare_ordered_bytes_generator_only, runner::repo_root};

fn fixture_root(name: &str) -> PathBuf {
    tempfile::Builder::new()
        .prefix(&format!("text-escape-export-{name}-"))
        .tempdir_in(crate::artifacts::root_from_env().unwrap())
        .unwrap()
        .keep()
}

fn project(edits: &[(&str, Value)]) -> Vec<u8> {
    let base =
        fs::read(repo_root().join("tests/parity/interface-shells/two-region-prism.3mf")).unwrap();
    let mut archive = zip::ZipArchive::new(Cursor::new(base)).unwrap();
    let mut writer = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for index in 0..archive.len() {
        let mut entry = archive.by_index(index).unwrap();
        let name = entry.name().to_owned();
        let mut bytes = Vec::new();
        entry.read_to_end(&mut bytes).unwrap();
        if name == "Metadata/project_settings.config" {
            let mut settings: Value = serde_json::from_slice(&bytes).unwrap();
            for (key, value) in edits {
                settings[*key] = value.clone();
            }
            bytes = serde_json::to_vec(&settings).unwrap();
        }
        writer
            .start_file(name, zip::write::SimpleFileOptions::default())
            .unwrap();
        writer.write_all(&bytes).unwrap();
    }
    writer.finish().unwrap().into_inner()
}

fn copy_presets(cwd: &Path) {
    for name in ["machine.json", "process.json", "pla.json", "petg.json"] {
        fs::copy(
            repo_root()
                .join("tests/parity/bbl-explicit-settings")
                .join(name),
            cwd.join(name),
        )
        .unwrap();
    }
}

type Files = BTreeMap<String, Vec<u8>>;

struct Outcome {
    code: Option<i32>,
    stdout: Vec<u8>,
    stderr: Vec<u8>,
    files: Files,
}

fn run(bin: &Path, cwd: &Path, args: &[String]) -> Outcome {
    fs::create_dir_all(cwd.join("out")).unwrap();
    let output = Command::new(bin)
        .current_dir(cwd)
        .args(args)
        .output()
        .unwrap();
    let mut files = Files::new();
    fn walk(root: &Path, dir: &Path, files: &mut Files) {
        for entry in fs::read_dir(dir).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                walk(root, &path, files);
            } else {
                files.insert(
                    path.strip_prefix(root)
                        .unwrap()
                        .to_string_lossy()
                        .into_owned(),
                    fs::read(&path).unwrap(),
                );
            }
        }
    }
    walk(cwd, cwd, &mut files);
    Outcome {
        code: output.status.code(),
        stdout: output.stdout,
        stderr: output.stderr,
        files,
    }
}

fn normalize_3mf(bytes: &[u8]) -> Vec<(String, Vec<u8>)> {
    let mut archive = zip::ZipArchive::new(Cursor::new(bytes)).unwrap();
    let mut members = Vec::new();
    for index in 0..archive.len() {
        let mut member = archive.by_index(index).unwrap();
        let mut body = Vec::new();
        member.read_to_end(&mut body).unwrap();
        if member.name().ends_with(".json")
            && let Ok(mut value) = serde_json::from_slice::<Value>(&body)
            && let Some(map) = value.as_object_mut()
        {
            map.retain(|key, _| !key.contains("time"));
            body = serde_json::to_vec(&value).unwrap();
        }
        members.push((member.name().to_owned(), body));
    }
    members.sort_by(|left, right| left.0.cmp(&right.0));
    members
}

fn strip_timings(bytes: &[u8]) -> String {
    let mut text = String::from_utf8(bytes.to_vec()).unwrap();
    for key in ["prepare_time", "export_time"] {
        let prefix = format!("\"{key}\": ");
        let Some(at) = text.find(&prefix) else {
            continue;
        };
        let start = at + prefix.len();
        let digits = text[start..].bytes().take_while(u8::is_ascii_digit).count();
        text.replace_range(start..start + digits, "0");
    }
    text
}

fn compare(label: &str, root: &Path, native: &Outcome, ares: &Outcome) {
    assert_eq!(ares.code, native.code, "{label}: exit {root:?}");
    assert_eq!(ares.stdout, native.stdout, "{label}: stdout {root:?}");
    assert_eq!(ares.stderr, native.stderr, "{label}: stderr {root:?}");
    let check_log = label.starts_with("preset-");
    let names = |files: &Files| {
        files
            .keys()
            .filter(|name| check_log || name.as_str() != "00000.log")
            .cloned()
            .collect::<Vec<_>>()
    };
    assert_eq!(
        names(&ares.files),
        names(&native.files),
        "{label}: files {root:?}"
    );
    for (name, expected) in &native.files {
        if name == "00000.log" && !check_log {
            continue;
        }
        let actual = &ares.files[name];
        if name == "00000.log" {
            assert_eq!(actual, expected, "{label}: {name} {root:?}");
        } else if name.ends_with("result.json") {
            assert_eq!(
                strip_timings(actual),
                strip_timings(expected),
                "{label}: {name} {root:?}"
            );
        } else if name.ends_with(".3mf") {
            assert_eq!(
                normalize_3mf(actual),
                normalize_3mf(expected),
                "{label}: {name} {root:?}"
            );
        } else if name.ends_with(".gcode") {
            compare_ordered_bytes_generator_only(expected, actual)
                .unwrap_or_else(|error| panic!("{label}: {name}: {root:?}: {error}"));
        } else {
            assert_eq!(actual, expected, "{label}: {name} {root:?}");
        }
    }
}

fn check(runner: &OrcaRunner, root: &Path, label: &str, input: &[u8], args: &[String]) {
    let native = root.join(label).join("native");
    let ares = root.join(label).join("ares");
    for dir in [&native, &ares] {
        fs::create_dir_all(dir).unwrap();
        fs::write(dir.join("input.3mf"), input).unwrap();
    }
    let native = run(runner.bin(), &native, args);
    let ares = run(Path::new(env!("CARGO_BIN_EXE_ares")), &ares, args);
    compare(label, root, &native, &ares);
}

fn strings(args: &[&str]) -> Vec<String> {
    args.iter().map(|arg| (*arg).to_owned()).collect()
}

#[test]
fn preset_trailing_escape_diagnostic_channel_matches_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = fixture_root("preset");
    let input =
        fs::read(repo_root().join("tests/parity/interface-shells/two-region-prism.3mf")).unwrap();
    let machine = |cwd: &Path, dir: &str| {
        let mut value: Value = serde_json::from_slice(
            &fs::read(repo_root().join("tests/parity/bbl-explicit-settings/machine.json")).unwrap(),
        )
        .unwrap();
        value["machine_start_gcode"] = json!("\\");
        fs::write(
            cwd.join(dir).join("machine.json"),
            serde_json::to_vec(&value).unwrap(),
        )
        .unwrap();
    };
    // The helpers copy presets inside check; patch each staged preset before running.
    for (label, args) in [
        (
            "preset-slice",
            strings(&[
                "--slice",
                "1",
                "--outputdir",
                "out",
                "--load-settings",
                "machine.json;process.json",
                "input.3mf",
            ]),
        ),
        (
            "preset-export",
            strings(&[
                "--export-settings",
                "out/s.json",
                "--load-settings",
                "machine.json;process.json",
                "input.3mf",
            ]),
        ),
        (
            "preset-debug0",
            strings(&[
                "--debug",
                "0",
                "--slice",
                "1",
                "--outputdir",
                "out",
                "--load-settings",
                "machine.json;process.json",
                "input.3mf",
            ]),
        ),
    ] {
        let native = root.join(label).join("native");
        let ares = root.join(label).join("ares");
        for dir in [&native, &ares] {
            fs::create_dir_all(dir).unwrap();
            fs::write(dir.join("input.3mf"), &input).unwrap();
            copy_presets(dir);
            machine(
                &root.join(label),
                if dir == &native { "native" } else { "ares" },
            );
        }
        let native_out = run(runner.bin(), &native, &args);
        let ares_out = run(Path::new(env!("CARGO_BIN_EXE_ares")), &ares, &args);
        compare(label, &root, &native_out, &ares_out);
    }
}

#[test]
fn trailing_printer_model_export_settings_exit_matches_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = fixture_root("printer-model");
    let input = project(&[("printer_model", json!("Bambu Lab X1 Carbon 0.4 nozzle\\"))]);
    let args = strings(&[
        "--debug",
        "0",
        "--export-settings",
        "out/s.json",
        "input.3mf",
    ]);
    check(
        &runner,
        &root,
        "printer-model-export-settings",
        &input,
        &args,
    );
}

#[test]
fn escaped_post_process_export_routes_respect_normative_check() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = fixture_root("post-process");
    for (suffix, value) in [("newline", json!(["\\n"])), ("quote", json!(["\\\""]))] {
        let input = project(&[("post_process", value)]);
        for (route, args) in [
            ("settings", ["--export-settings", "out/s.json"]),
            ("3mf", ["--export-3mf", "out/x.3mf"]),
        ] {
            for (mode, flag) in [
                ("off", "--normative-check=0"),
                ("on", "--normative-check=1"),
            ] {
                let mut argv = vec![flag.to_owned()];
                argv.extend(strings(&args));
                argv.push("input.3mf".to_owned());
                check(
                    &runner,
                    &root,
                    &format!("post-{suffix}-{route}-{mode}"),
                    &input,
                    &argv,
                );
            }
        }
    }
}
