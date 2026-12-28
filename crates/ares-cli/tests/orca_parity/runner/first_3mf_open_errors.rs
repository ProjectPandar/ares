#![cfg(target_os = "linux")]
//! First positional 3MF open failures across direct CLI routes
//! (`OrcaSlicer.cpp:1736-1760`, `:2020-2026`; `bbs_3mf.cpp:2806-2810`).
use std::{
    collections::BTreeMap,
    fs,
    io::{Cursor, Read},
    path::Path,
    process::{Command, Output},
};

use serde_json::Value;

use crate::{orca_job_appdir, runner::OrcaRunner};

const FIXTURES: &[(&str, &[u8])] = &[
    ("missing", &[]),
    ("empty", &[]),
    (
        "not_zip",
        include_bytes!("../../../../../tests/parity/first-3mf-open-errors/garbage.3mf"),
    ),
    (
        "no_model",
        include_bytes!("../../../../../tests/parity/first-3mf-open-errors/no_model.3mf"),
    ),
    (
        "bad_xml",
        include_bytes!("../../../../../tests/parity/first-3mf-open-errors/bad_xml.3mf"),
    ),
    (
        "bad_json",
        include_bytes!("../../../../../tests/parity/first-3mf-open-errors/bad_json.3mf"),
    ),
];

const ROUTES: &[(&str, &[&str])] = &[
    ("info", &["--info"]),
    ("strict", &["--strict"]),
    ("inspect_paint", &["--inspect-paint"]),
    ("inspect_mesh", &["--inspect-mesh"]),
    ("export_stl", &["--export-stl", "--outputdir", "out"]),
    ("export_stls", &["--export-stls", "out"]),
    ("export_3mf", &["--export-3mf", "out/x.3mf"]),
    ("export_settings", &["--export-settings", "s.json"]),
    ("slice_1", &["--slice", "1", "--outputdir", "out"]),
];

#[derive(Debug, PartialEq)]
pub(crate) struct Observation {
    pub(crate) rc: Option<i32>,
    pub(crate) stdout: String,
    pub(crate) stderr: String,
    pub(crate) result_json: Option<(String, Value)>,
    pub(crate) files: Vec<String>,
    pub(crate) contents: Vec<(String, String)>,
}

#[test]
fn first_3mf_open_failures_match_native_route_table() {
    let runner = OrcaRunner::from_env().unwrap().unwrap();
    let root = tempfile::Builder::new()
        .prefix("first-3mf-open-errors-")
        .tempdir_in(crate::artifacts::root_from_env().unwrap())
        .unwrap()
        .keep();
    let inputs = root.join("in");
    fs::create_dir(&inputs).unwrap();
    let job = orca_job_appdir::job_appdir(root.join("native-job"));
    for (fixture, bytes) in FIXTURES {
        let input = inputs.join(format!("{fixture}.3mf"));
        if *fixture == "empty" {
            fs::write(&input, b"").unwrap();
        } else if *fixture != "missing" {
            fs::write(&input, bytes).unwrap();
        }
        for (route, args) in ROUTES {
            let native = observe(
                runner.bin(),
                (&root, &job),
                (fixture, route, "native"),
                args,
                &input,
            );
            let ares = observe(
                Path::new(env!("CARGO_BIN_EXE_ares")),
                (&root, &job),
                (fixture, route, "ares"),
                args,
                &input,
            );
            assert_eq!(
                native, ares,
                "fixture {fixture} route {route} at {:?}",
                root
            );
        }
    }
    fs::write(
        root.join("comparison.json"),
        serde_json::to_vec_pretty(&serde_json::json!({
            "fixtures": FIXTURES.iter().map(|(name, _)| *name).collect::<Vec<_>>(),
            "routes": ROUTES.iter().map(|(name, _)| *name).collect::<Vec<_>>(),
            "mismatches": [],
        }))
        .unwrap(),
    )
    .unwrap();
}

#[test]
fn first_3mf_open_errors_default_debug_log_matches_native() {
    let runner = OrcaRunner::from_env().unwrap().unwrap();
    let root = tempfile::Builder::new()
        .prefix("first-3mf-open-log-")
        .tempdir_in(crate::artifacts::root_from_env().unwrap())
        .unwrap()
        .keep();
    let inputs = root.join("in");
    fs::create_dir(&inputs).unwrap();
    let job = orca_job_appdir::job_appdir(root.join("native-job"));
    let log_routes: &[(&str, &[&str])] = &[
        (
            "slice_0_export_3mf",
            &[
                "--slice",
                "0",
                "--export-3mf",
                "out.3mf",
                "--outputdir",
                "out",
            ],
        ),
        (
            "export_3mf",
            &["--export-3mf", "out.3mf", "--outputdir", "out"],
        ),
    ];
    for (fixture, bytes) in FIXTURES
        .iter()
        .filter(|(name, _)| matches!(*name, "empty" | "not_zip" | "bad_json"))
    {
        let input = inputs.join(format!("{fixture}.3mf"));
        if *fixture == "empty" {
            fs::write(&input, b"").unwrap();
        } else {
            fs::write(&input, bytes).unwrap();
        }
        for (route, args) in log_routes {
            let native = observe_default_debug(
                runner.bin(),
                (&root, &job),
                (fixture, route, "native"),
                args,
                &input,
            );
            let ares = observe_default_debug(
                Path::new(env!("CARGO_BIN_EXE_ares")),
                (&root, &job),
                (fixture, route, "ares"),
                args,
                &input,
            );
            assert_eq!(
                ares, native,
                "default-debug fixture {fixture} route {route} at {:?}",
                root
            );
        }
    }
}

fn observe_default_debug(
    bin: &Path,
    (root, job): (&Path, &Path),
    (fixture, route, lane): (&str, &str, &str),
    args: &[&str],
    input: &Path,
) -> (Option<i32>, Vec<String>, Vec<(String, String)>) {
    let cwd = root.join("run").join(fixture).join(route).join(lane);
    fs::create_dir_all(cwd.join("out")).unwrap();
    let output = crate::runner::native_command::output(
        Command::new(bin)
            .current_dir(&cwd)
            .env("ORCA_JOB_APPDIR", job)
            .env("ORCA_250_JOB_APPDIR", job)
            .env_remove("DISPLAY")
            .env_remove("WAYLAND_DISPLAY")
            .args(args)
            .arg(input),
    );
    let log = fs::read_to_string(cwd.join("00000.log")).unwrap_or_default();
    let lines = normalize_bytes(log.as_bytes(), &cwd, input, root)
        .lines()
        .filter(|line| {
            !line.contains("error_code 65550")
                && !line.contains("error_code 65542")
                && !line.contains("glfwInit return error")
                && !line.contains("Failed to detect any supported platform")
                && !line.contains("Failed to create GLFW window")
                && !line.contains("OpenGL context unavailable")
        })
        .map(normalize_temp_config_line)
        .collect();
    let digests = if cwd.join("out/out.3mf").exists() {
        content_digests(&cwd, &["out/out.3mf".to_owned()])
    } else {
        Vec::new()
    };
    (output.status.code(), lines, digests)
}

fn normalize_temp_config_line(line: &str) -> String {
    const PREFIX: &str = "load_from_json: parse ";
    const SUFFIX: &str = "/_temp_3.config got ";
    if let Some(rest) = line.strip_prefix(PREFIX)
        && let Some(end) = rest.find(SUFFIX)
    {
        let path = &rest[..end];
        assert!(
            path.contains("/orcaslicer_model/"),
            "unexpected temp config path: {path}"
        );
        return format!("{PREFIX}<TEMP_CONFIG> got {}", &rest[end + SUFFIX.len()..]);
    }
    line.to_owned()
}

pub(crate) fn observe(
    bin: &Path,
    root_job: (&Path, &Path),
    label: (&str, &str, &str),
    args: &[&str],
    input: &Path,
) -> Observation {
    observe_inputs(bin, root_job, label, args, &[input])
}

pub(crate) fn observe_inputs(
    bin: &Path,
    (root, job): (&Path, &Path),
    (fixture, route, lane): (&str, &str, &str),
    args: &[&str],
    inputs: &[&Path],
) -> Observation {
    let input = inputs.first().copied().unwrap_or_else(|| Path::new(""));
    let cwd = root.join("run").join(fixture).join(route).join(lane);
    fs::create_dir_all(cwd.join("out")).unwrap();
    let output = crate::runner::native_command::output(
        Command::new(bin)
            .current_dir(&cwd)
            .env("ORCA_JOB_APPDIR", job)
            .env("ORCA_250_JOB_APPDIR", job)
            .arg("--debug")
            .arg("0")
            .args(args)
            .args(inputs),
    );
    observation(&cwd, (root, input), &output)
}

pub(crate) fn observation(
    cwd: &Path,
    (root, input): (&Path, &Path),
    output: &Output,
) -> Observation {
    let result_path = if cwd.join("result.json").exists() {
        Some(("result.json".to_owned(), cwd.join("result.json")))
    } else if cwd.join("out/result.json").exists() {
        Some(("out/result.json".to_owned(), cwd.join("out/result.json")))
    } else {
        None
    };
    let result_json = result_path.map(|(path, file)| {
        let value: Value = serde_json::from_slice(&fs::read(file).unwrap()).unwrap();
        (path, normalize_value(value, cwd, input, root))
    });
    let mut files = Vec::new();
    collect_files(cwd, cwd, &mut files);
    files.sort();
    let contents = content_digests(cwd, &files);
    Observation {
        rc: output.status.code(),
        stdout: normalize_bytes(&output.stdout, cwd, input, root),
        stderr: normalize_bytes(&output.stderr, cwd, input, root),
        result_json,
        files,
        contents,
    }
}

fn content_digests(base: &Path, files: &[String]) -> Vec<(String, String)> {
    let mut digests = Vec::new();
    for relative in files {
        let bytes = fs::read(base.join(relative)).unwrap();
        if relative.ends_with(".3mf") {
            let mut archive = zip::ZipArchive::new(Cursor::new(bytes)).unwrap();
            let mut members = BTreeMap::new();
            for index in 0..archive.len() {
                let mut member = archive.by_index(index).unwrap();
                let name = member.name().to_owned();
                let mut data = Vec::new();
                member.read_to_end(&mut data).unwrap();
                let digest = content_digest(&name, &data);
                members.insert(name, digest);
            }
            for (name, digest) in members {
                digests.push((format!("{relative}!{name}"), digest));
            }
        } else {
            digests.push((relative.clone(), content_digest(relative, &bytes)));
        }
    }
    digests
}

fn content_digest(name: &str, bytes: &[u8]) -> String {
    let bytes = if name.ends_with(".json") && bytes.contains(&b'"') {
        match serde_json::from_slice::<Value>(bytes) {
            Ok(value) => serde_json::to_vec(&strip_times(value)).unwrap_or_else(|_| bytes.to_vec()),
            Err(_) => bytes.to_vec(),
        }
    } else {
        bytes.to_vec()
    };
    let normalized = bytes
        .split(|byte| *byte == b'\n')
        .filter(|line| !line.windows(12).any(|window| window == b"generated by"))
        .filter(|line| !line.starts_with(b"; filament_dev_"))
        .collect::<Vec<_>>()
        .join(&b'\n');
    crate::runner::native_api_cli::sha(&normalized)
}

fn strip_times(value: Value) -> Value {
    match value {
        Value::Array(items) => Value::Array(items.into_iter().map(strip_times).collect()),
        Value::Object(map) => Value::Object(
            map.into_iter()
                .filter(|(key, value)| {
                    !(key.to_ascii_lowercase().contains("time") && value.is_number())
                })
                .map(|(key, value)| (key, strip_times(value)))
                .collect(),
        ),
        other => other,
    }
}

fn collect_files(base: &Path, current: &Path, files: &mut Vec<String>) {
    for entry in fs::read_dir(current).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            collect_files(base, &path, files);
        } else {
            let relative = path.strip_prefix(base).unwrap().to_string_lossy();
            if relative != "result.json" && relative != "out/result.json" {
                files.push(relative.replace('\\', "/"));
            }
        }
    }
}

fn normalize_bytes(bytes: &[u8], cwd: &Path, input: &Path, root: &Path) -> String {
    let text = String::from_utf8_lossy(bytes);
    let text = text.replace(&input.to_string_lossy().to_string(), "<INPUT>");
    let text = text.replace(&root.to_string_lossy().to_string(), "<ROOT>");
    text.replace(&cwd.to_string_lossy().to_string(), "<CWD>")
}

fn normalize_value(value: Value, cwd: &Path, input: &Path, root: &Path) -> Value {
    match value {
        Value::String(text) => {
            let text = text.replace(&input.to_string_lossy().to_string(), "<INPUT>");
            let text = text.replace(&root.to_string_lossy().to_string(), "<ROOT>");
            Value::String(text.replace(&cwd.to_string_lossy().to_string(), "<CWD>"))
        }
        Value::Array(items) => Value::Array(
            items
                .into_iter()
                .map(|item| normalize_value(item, cwd, input, root))
                .collect(),
        ),
        Value::Object(map) => Value::Object(
            map.into_iter()
                .map(|(key, item)| {
                    let item = if key.to_ascii_lowercase().contains("time") && item.is_number() {
                        Value::Number(0.into())
                    } else {
                        normalize_value(item, cwd, input, root)
                    };
                    (key, item)
                })
                .collect(),
        ),
        other => other,
    }
}
