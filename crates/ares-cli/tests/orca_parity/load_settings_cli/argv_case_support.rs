#![cfg(target_os = "linux")]

use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
    process::Command,
};

use serde_json::Value;

use super::project_preset_support::{artifact_root, native_environment, repo};

fn parity() -> PathBuf {
    repo().join("tests/parity")
}

pub(crate) fn stage(root: &Path, rel: &str) -> PathBuf {
    let dest = root.join("input").join(rel);
    if !dest.exists() {
        fs::create_dir_all(dest.parent().unwrap()).unwrap();
        fs::copy(parity().join(rel), &dest).unwrap();
    }
    dest
}

fn snapshot_inputs(root: &Path) -> BTreeMap<String, Vec<u8>> {
    fn walk(base: &Path, dir: &Path, out: &mut BTreeMap<String, Vec<u8>>) {
        let Ok(entries) = fs::read_dir(dir) else {
            return;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                walk(base, &path, out);
            } else {
                let rel = path
                    .strip_prefix(base)
                    .unwrap()
                    .to_string_lossy()
                    .replace('\\', "/");
                out.insert(rel, fs::read(&path).unwrap());
            }
        }
    }
    let mut out = BTreeMap::new();
    walk(root, &root.join("input"), &mut out);
    out
}

fn restore_inputs(root: &Path, snapshot: &BTreeMap<String, Vec<u8>>) {
    for (rel, bytes) in snapshot {
        fs::write(root.join(rel), bytes).unwrap();
    }
}

fn changed_inputs(root: &Path, snapshot: &BTreeMap<String, Vec<u8>>) -> BTreeMap<String, Vec<u8>> {
    snapshot_inputs(root)
        .into_iter()
        .filter(|(rel, bytes)| snapshot.get(rel) != Some(bytes))
        .collect()
}

fn run_argv(
    root: &Path,
    engine: &str,
    args: &[String],
) -> (Option<i32>, Vec<u8>, Vec<u8>, PathBuf) {
    let cwd = root.join(engine);
    fs::create_dir_all(cwd.join("out")).unwrap();
    fs::create_dir_all(root.join("tmp")).unwrap();
    let bin = match engine {
        "native" => native_environment::binary("ARES_ORCA_BIN").unwrap(),
        _ => PathBuf::from(env!("CARGO_BIN_EXE_ares")),
    };
    let appdir = crate::orca_job_appdir::job_appdir(root.join("app"));
    let output = Command::new(bin)
        .current_dir(&cwd)
        .env("TMPDIR", root.join("tmp"))
        .env("ORCA_250_JOB_APPDIR", &appdir)
        .env("ORCA_JOB_APPDIR", &appdir)
        .env_remove("DISPLAY")
        .env_remove("WAYLAND_DISPLAY")
        .env_remove("LD_LIBRARY_PATH")
        .args(args)
        .output()
        .unwrap();
    (output.status.code(), output.stdout, output.stderr, cwd)
}

fn normalized(bytes: &[u8], cwd: &Path) -> Vec<u8> {
    let text = String::from_utf8_lossy(bytes);
    let cwd = cwd.to_string_lossy().replace('\\', "/");
    text.replace(&cwd, "<CWD>").into_bytes()
}

fn result_summary(path: &Path) -> Option<Value> {
    let mut value: Value = serde_json::from_slice(&fs::read(path).ok()?).ok()?;
    let object = value.as_object_mut()?;
    object.remove("prepare_time");
    object.remove("export_time");
    Some(value)
}

fn files(root: &Path) -> BTreeMap<String, Vec<u8>> {
    fn walk(base: &Path, dir: &Path, out: &mut BTreeMap<String, Vec<u8>>) {
        let Ok(entries) = fs::read_dir(dir) else {
            return;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                walk(base, &path, out);
                continue;
            }
            let rel = path
                .strip_prefix(base)
                .unwrap()
                .to_string_lossy()
                .replace('\\', "/");
            if rel.starts_with("input/")
                || rel.starts_with("out/cache/")
                || rel == "out/result.json"
            {
                continue;
            }
            out.insert(rel, fs::read(&path).unwrap());
        }
    }
    let mut out = BTreeMap::new();
    walk(root, root, &mut out);
    out
}

/// Runs native and Ares with the same argv and compares exit code, streams,
/// result.json (without timing fields) and all produced files.
pub(crate) fn compare(root: &Path, args: &[String]) {
    let snapshot = snapshot_inputs(root);
    let native = run_argv(root, "native", args);
    let native_inputs = changed_inputs(root, &snapshot);
    restore_inputs(root, &snapshot);
    let ares = run_argv(root, "ares", args);
    let ares_inputs = changed_inputs(root, &snapshot);
    assert_eq!(
        ares_inputs.keys().collect::<Vec<_>>(),
        native_inputs.keys().collect::<Vec<_>>(),
        "changed inputs {root:?}"
    );
    for (name, native_bytes) in &native_inputs {
        let ares_bytes = &ares_inputs[name];
        let same_json = serde_json::from_slice::<Value>(native_bytes)
            .ok()
            .zip(serde_json::from_slice::<Value>(ares_bytes).ok())
            .is_some_and(|(native, ares)| native == ares);
        assert!(
            same_json || ares_bytes == native_bytes,
            "changed input {name} {root:?}"
        );
    }
    assert_eq!(ares.0, native.0, "exit code {root:?}");
    assert_eq!(
        normalized(&ares.1, &ares.3),
        normalized(&native.1, &native.3),
        "stdout {root:?}"
    );
    assert_eq!(
        normalized(&ares.2, &ares.3),
        normalized(&native.2, &native.3),
        "stderr {root:?}"
    );
    let native_result = result_summary(&native.3.join("out/result.json"));
    let ares_result = result_summary(&ares.3.join("out/result.json"));
    assert_eq!(ares_result, native_result, "result.json {root:?}");
    let native_files = files(&native.3);
    let ares_files = files(&ares.3);
    assert_eq!(
        ares_files.keys().collect::<Vec<_>>(),
        native_files.keys().collect::<Vec<_>>(),
        "produced files {root:?}"
    );
    for (name, native_bytes) in &native_files {
        let ares_bytes = &ares_files[name];
        if name.ends_with(".json") {
            let native_json: Value = serde_json::from_slice(native_bytes).unwrap();
            let ares_json: Value = serde_json::from_slice(ares_bytes).unwrap();
            assert_eq!(ares_json, native_json, "JSON file {name} {root:?}");
        } else {
            assert_eq!(ares_bytes, native_bytes, "file {name} {root:?}");
        }
    }
}

pub(crate) fn case(prefix: &str) -> PathBuf {
    artifact_root(prefix)
}

pub(crate) fn base_args(options: &[&str]) -> Vec<String> {
    let mut args = vec![
        "--debug".to_owned(),
        "0".to_owned(),
        "--outputdir".to_owned(),
        "out".to_owned(),
    ];
    args.extend(options.iter().map(|value| (*value).to_owned()));
    args
}
