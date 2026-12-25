use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
    process::{Command, Output},
};

use crate::runner::OrcaRunner;

pub(super) struct RunResult {
    pub(super) code: Option<i32>,
    pub(super) stdout: String,
    pub(super) stderr: String,
    pub(super) files: BTreeMap<String, Vec<u8>>,
    pub(super) log_lines: Vec<String>,
}

pub(super) fn preset_paths() -> (String, String) {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../tests/parity/cli-explicit-machine-limits");
    let settings = format!(
        "{};{}",
        dir.join("machine.json").display(),
        dir.join("process.json").display()
    );
    let filament = dir.join("filament.json").display().to_string();
    (settings, filament)
}

pub(super) fn parity_fixture(rel: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../tests/parity")
        .join(rel)
}

fn collect_files(out_dir: &Path) -> BTreeMap<String, Vec<u8>> {
    fn walk(root: &Path, dir: &Path, out: &mut BTreeMap<String, Vec<u8>>) {
        let Ok(entries) = fs::read_dir(dir) else {
            return;
        };
        for entry in entries {
            let path = entry.unwrap().path();
            if path.is_dir() {
                walk(root, &path, out);
                continue;
            }
            let rel = path.strip_prefix(root).unwrap().to_string_lossy();
            if rel.ends_with(".log") {
                continue;
            }
            out.insert(rel.into_owned(), fs::read(&path).unwrap());
        }
    }
    let mut out = BTreeMap::new();
    walk(out_dir, out_dir, &mut out);
    out
}

pub(super) fn parse_log_messages(path: &Path) -> Vec<String> {
    let Ok(text) = fs::read_to_string(path) else {
        return Vec::new();
    };
    text.lines()
        .map(|line| {
            for marker in ["[error]   ", "[warning] ", "[fatal]   "] {
                if let Some((_, msg)) = line.split_once(marker) {
                    return msg.to_owned();
                }
            }
            line.to_owned()
        })
        .collect()
}

fn finish(output: Output, out_dir: &Path, log_path: &Path) -> RunResult {
    RunResult {
        code: output.status.code(),
        stdout: String::from_utf8_lossy(&output.stdout).into_owned(),
        stderr: String::from_utf8_lossy(&output.stderr).into_owned(),
        files: collect_files(out_dir),
        log_lines: parse_log_messages(log_path),
    }
}

pub(super) fn run_native(runner: &OrcaRunner, root: &Path, args: &[&str]) -> RunResult {
    let out_dir = root.join("out");
    fs::create_dir_all(&out_dir).unwrap();
    let log_path = out_dir.join("run.log");
    let mut cmd = Command::new(runner.bin());
    cmd.current_dir(root)
        .env("LC_ALL", "C")
        .env_remove("DISPLAY")
        .env_remove("WAYLAND_DISPLAY")
        .args(args)
        .args(["--outputdir", "out", "--logfile", "out/run.log"]);
    let output = if crate::runner::native_command::is_native(Path::new(cmd.get_program())) {
        let capture = root.with_file_name(format!(
            "{}.native.oracle",
            root.file_name().unwrap().to_string_lossy()
        ));
        crate::runner::native_command::run(&mut cmd, &capture)
    } else {
        cmd.output().unwrap()
    };
    finish(output, &out_dir, &log_path)
}

pub(super) fn run_ares(root: &Path, subcommand: Option<&str>, args: &[&str]) -> RunResult {
    let out_dir = root.join("out");
    fs::create_dir_all(&out_dir).unwrap();
    let log_path = out_dir.join("run.log");
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_ares"));
    cmd.current_dir(root)
        .env("LC_ALL", "C")
        .env_remove("DISPLAY")
        .env_remove("WAYLAND_DISPLAY");
    if let Some(sub) = subcommand {
        cmd.arg(sub);
    }
    cmd.args(args).args(["--outputdir", "out"]);
    if subcommand.is_none() {
        cmd.args(["--logfile", "out/run.log"]);
    }
    let output = cmd.output().unwrap();
    finish(output, &out_dir, &log_path)
}

pub(super) fn normalize_result_json(bytes: &[u8]) -> serde_json::Value {
    let mut value: serde_json::Value = serde_json::from_slice(bytes).unwrap();
    if let Some(obj) = value.as_object_mut() {
        for key in [
            "prepare_time",
            "export_time",
            "sliced_time",
            "sliced_time_with_cache",
        ] {
            if obj.contains_key(key) {
                obj.insert(key.into(), 0.into());
            }
        }
        if let Some(serde_json::Value::Array(plates)) = obj.get_mut("sliced_plates") {
            for plate in plates.iter_mut().filter_map(|p| p.as_object_mut()) {
                plate.insert("sliced_time".into(), 0.into());
                plate.insert("sliced_time_with_cache".into(), 0.into());
            }
        }
    }
    value
}

pub(super) fn normalize_gcode(bytes: &[u8], strip_model_label_id: bool) -> Vec<u8> {
    let mut out = Vec::with_capacity(bytes.len());
    for (idx, line) in bytes.split(|&b| b == b'\n').enumerate() {
        if idx > 0 {
            out.push(b'\n');
        }
        if line.starts_with(b"; generated by ") {
            out.extend_from_slice(b"; generated by X");
        } else if strip_model_label_id
            && (line.starts_with(b"; model label id: ")
                || line.starts_with(b"; start printing object, unique label id: ")
                || line.starts_with(b"; stop printing object, unique label id: "))
        {
            let prefix_len = line.iter().rposition(|&b| b == b':').map_or(0, |i| i + 2);
            out.extend_from_slice(&line[..prefix_len]);
            out.push(b'X');
        } else {
            out.extend_from_slice(line);
        }
    }
    out
}

pub(super) fn assert_equal_outputs(
    label: &str,
    native: &RunResult,
    ares: &RunResult,
    strip_model_label_id: bool,
) {
    assert_eq!(ares.code, native.code, "{label}: exit code");
    assert_eq!(ares.stdout, native.stdout, "{label}: stdout");
    assert_eq!(ares.stderr, native.stderr, "{label}: stderr");
    let n_keys: Vec<_> = native.files.keys().collect();
    let a_keys: Vec<_> = ares.files.keys().collect();
    assert_eq!(a_keys, n_keys, "{label}: output file list");
    for (name, n_bytes) in &native.files {
        let a_bytes = &ares.files[name];
        if name == "result.json" {
            assert_eq!(
                normalize_result_json(a_bytes),
                normalize_result_json(n_bytes),
                "{label}: result.json"
            );
        } else if name.ends_with(".gcode") {
            let n_norm = normalize_gcode(n_bytes, strip_model_label_id);
            let a_norm = normalize_gcode(a_bytes, strip_model_label_id);
            if a_norm != n_norm {
                let first = n_norm
                    .split(|&b| b == b'\n')
                    .zip(a_norm.split(|&b| b == b'\n'))
                    .enumerate()
                    .find(|(_, (n, a))| n != a);
                panic!(
                    "{label}: gcode diff in {name} (native={}B ares={}B) first={:?}",
                    n_norm.len(),
                    a_norm.len(),
                    first.map(|(i, (n, a))| (
                        i + 1,
                        String::from_utf8_lossy(n).into_owned(),
                        String::from_utf8_lossy(a).into_owned()
                    ))
                );
            }
        } else {
            assert_eq!(a_bytes, n_bytes, "{label}: file bytes for {name}");
        }
    }
}
