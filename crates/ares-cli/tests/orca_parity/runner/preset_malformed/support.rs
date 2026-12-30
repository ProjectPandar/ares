#![cfg(target_os = "linux")]

use crate::runner::native_command::Command;
use std::{
    collections::BTreeMap,
    fs,
    io::{Cursor, Read},
    path::{Path, PathBuf},
};

use serde_json::Value;

use super::super::OrcaRunner;
use crate::{
    golden::compare_ordered_bytes_generator_only, native_wall_clock::result_comparison_bytes,
    runner::repo_root,
};

pub(crate) const LOAD: [&str; 4] = [
    "--load-settings",
    "machine.json;process.json",
    "--load-filaments",
    "pla.json;petg.json",
];
pub(crate) const SLICE: [&str; 4] = ["--slice", "1", "--outputdir", "out"];
pub(crate) const SETTINGS: [&str; 2] = ["--export-settings", "out/s.json"];
pub(crate) const THREE_MF: [&str; 2] = ["--export-3mf", "out/x.3mf"];
pub(crate) const STL: [&str; 3] = ["--export-stl", "--outputdir", "out"];

pub(crate) fn fixture_root(name: &str) -> PathBuf {
    tempfile::Builder::new()
        .prefix(&format!("preset-malformed-{name}-"))
        .tempdir_in(crate::artifacts::root_from_env().unwrap())
        .unwrap()
        .keep()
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

fn mutate(cwd: &Path, (file, key, value): (&str, &str, Value)) {
    let path = cwd.join(file);
    let mut document: Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
    document[key] = value;
    fs::write(&path, serde_json::to_vec(&document).unwrap()).unwrap();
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

fn log_lines(bytes: &[u8]) -> Vec<String> {
    String::from_utf8_lossy(bytes)
        .lines()
        .filter(|line| {
            !line.contains("error_code 65550")
                && !line.contains("error_code 65542")
                && !line.contains("glfwInit return error")
                && !line.contains("Failed to detect any supported platform")
                && !line.contains("Failed to create GLFW window")
                && !line.contains("OpenGL context unavailable")
        })
        .map(str::to_owned)
        .collect()
}

fn compare(label: &str, root: &Path, native: &Outcome, ares: &Outcome) {
    assert_eq!(ares.code, native.code, "{label}: exit {root:?}");
    assert_eq!(ares.stdout, native.stdout, "{label}: stdout {root:?}");
    assert_eq!(ares.stderr, native.stderr, "{label}: stderr {root:?}");
    let names = |files: &Files| {
        files
            .keys()
            .filter(|name| {
                name.as_str() != "00000.log"
                    || !log_lines(&files["00000.log"]).is_empty()
                    || !native.files.contains_key("00000.log")
            })
            .cloned()
            .collect::<Vec<_>>()
    };
    assert_eq!(
        names(&ares.files),
        names(&native.files),
        "{label}: files {root:?}"
    );
    for (name, expected) in &native.files {
        if name == "00000.log" && log_lines(expected).is_empty() && !ares.files.contains_key(name) {
            continue;
        }
        let actual = &ares.files[name];
        if name == "00000.log" {
            assert_eq!(
                log_lines(actual),
                log_lines(expected),
                "{label}: log {root:?}"
            );
        } else if name.ends_with("result.json") {
            assert_eq!(
                result_comparison_bytes(actual),
                result_comparison_bytes(expected),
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

pub(crate) fn check(
    runner: &OrcaRunner,
    root: &Path,
    label: &str,
    mutation: Option<(&str, &str, Value)>,
    route: &[&str],
) {
    let edits: Vec<_> = mutation.into_iter().collect();
    check_edits(runner, root, label, &edits, route);
}

pub(crate) fn check_edits(
    runner: &OrcaRunner,
    root: &Path,
    label: &str,
    edits: &[(&str, &str, Value)],
    route: &[&str],
) {
    check_edits_fixture(
        runner,
        root,
        label,
        ("tests/parity/interface-shells/two-region-prism.3mf", edits),
        route,
    );
}

pub(crate) fn check_edits_fixture(
    runner: &OrcaRunner,
    root: &Path,
    label: &str,
    fixture: (&str, &[(&str, &str, Value)]),
    route: &[&str],
) {
    check_load_edits_fixture(runner, root, label, fixture, (&LOAD, route));
}

pub(crate) fn check_load_edits(
    runner: &OrcaRunner,
    root: &Path,
    label: &str,
    edits: &[(&str, &str, Value)],
    load_route: (&[&str], &[&str]),
) {
    check_load_edits_fixture(
        runner,
        root,
        label,
        ("tests/parity/interface-shells/two-region-prism.3mf", edits),
        load_route,
    );
}

pub(crate) fn check_load_edits_fixture(
    runner: &OrcaRunner,
    root: &Path,
    label: &str,
    (fixture, edits): (&str, &[(&str, &str, Value)]),
    (load, route): (&[&str], &[&str]),
) {
    let native = root.join(label).join("native");
    let ares = root.join(label).join("ares");
    for dir in [&native, &ares] {
        fs::create_dir_all(dir).unwrap();
        copy_presets(dir);
        fs::copy(repo_root().join(fixture), dir.join("input.3mf")).unwrap();
        for (file, key, value) in edits {
            mutate(dir, (file, key, value.clone()));
        }
    }
    let args: Vec<String> = load
        .iter()
        .chain(route)
        .chain(["input.3mf"].iter())
        .map(|value| (*value).to_owned())
        .collect();
    let native_out = run(runner.bin(), &native, &args);
    let ares_out = run(Path::new(env!("CARGO_BIN_EXE_ares")), &ares, &args);
    compare(label, root, &native_out, &ares_out);
}
