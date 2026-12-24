//! First positional 3MF open failures across direct CLI routes
//! (`OrcaSlicer.cpp:1736-1760`, `:2020-2026`; `bbs_3mf.cpp:2806-2810`).
use std::{fs, path::Path, process::Command};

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
struct Observation {
    rc: Option<i32>,
    stdout: String,
    stderr: String,
    result_json: Option<(String, Value)>,
    files: Vec<String>,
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

fn observe(
    bin: &Path,
    (root, job): (&Path, &Path),
    (fixture, route, lane): (&str, &str, &str),
    args: &[&str],
    input: &Path,
) -> Observation {
    let cwd = root.join("run").join(fixture).join(route).join(lane);
    fs::create_dir_all(cwd.join("out")).unwrap();
    let output = Command::new(bin)
        .current_dir(&cwd)
        .env("ORCA_JOB_APPDIR", job)
        .env("ORCA_250_JOB_APPDIR", job)
        .arg("--debug")
        .arg("0")
        .args(args)
        .arg(input)
        .output()
        .unwrap();
    let result_path = if cwd.join("result.json").exists() {
        Some(("result.json".to_owned(), cwd.join("result.json")))
    } else if cwd.join("out/result.json").exists() {
        Some(("out/result.json".to_owned(), cwd.join("out/result.json")))
    } else {
        None
    };
    let result_json = result_path.map(|(path, file)| {
        let value: Value = serde_json::from_slice(&fs::read(file).unwrap()).unwrap();
        (path, normalize_value(value, &cwd, input, root))
    });
    let mut files = Vec::new();
    collect_files(&cwd, &cwd, &mut files);
    files.sort();
    Observation {
        rc: output.status.code(),
        stdout: normalize_bytes(&output.stdout, &cwd, input, root),
        stderr: normalize_bytes(&output.stderr, &cwd, input, root),
        result_json,
        files,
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
                    let item = if matches!(key.as_str(), "prepare_time" | "export_time") {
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
