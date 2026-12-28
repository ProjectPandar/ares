#![cfg(target_os = "linux")]

use std::{
    collections::BTreeMap,
    ffi::OsString,
    fs,
    io::{Cursor, Read, Write},
    path::{Path, PathBuf},
    process::Output,
};

use serde_json::{Map, Value};
use zip::{ZipArchive, ZipWriter, write::SimpleFileOptions};

use crate::{
    artifacts,
    case_support::cli_run,
    native_wall_clock::result_comparison_bytes,
    runner::{OrcaRunner, repo_root},
};

mod layer_config_range_options;
mod model_range_parse_errors;
mod single_pass_legacy_substitutions;

pub(super) const SAVED_PROJECT: &str =
    "tests/parity/validation/load-settings-3mf/compatible-input.3mf";
pub(super) const STL_DIR: &str = "tests/parity/direct-stl-process-compatibility";
pub(super) const PROJECT_SETTINGS: &str = "Metadata/project_settings.config";

pub(super) struct RunOutcome {
    pub code: Option<i32>,
    pub stderr: String,
    pub result_json: Option<String>,
    pub cwd: PathBuf,
}

pub(super) fn work_root(prefix: &str) -> PathBuf {
    tempfile::Builder::new()
        .prefix(prefix)
        .tempdir_in(artifacts::root_from_env().unwrap())
        .unwrap()
        .keep()
}

pub(super) fn rewrite_3mf_member(
    base_path: &Path,
    member: &str,
    transform: impl FnOnce(Option<&[u8]>) -> Vec<u8>,
) -> Vec<u8> {
    let bytes = fs::read(base_path).unwrap();
    let mut reader = ZipArchive::new(Cursor::new(bytes)).unwrap();
    let mut out = Vec::new();
    let mut existing = None;
    {
        let mut writer = ZipWriter::new(Cursor::new(&mut out));
        let options = SimpleFileOptions::default();
        for index in 0..reader.len() {
            let mut entry = reader.by_index(index).unwrap();
            let name = entry.name().to_owned();
            let mut data = Vec::new();
            entry.read_to_end(&mut data).unwrap();
            if name == member {
                existing = Some(data);
                continue;
            }
            writer.start_file(&name, options).unwrap();
            writer.write_all(&data).unwrap();
        }
        let replaced = transform(existing.as_deref());
        writer.start_file(member, options).unwrap();
        writer.write_all(&replaced).unwrap();
        writer.finish().unwrap();
    }
    out
}

pub(super) fn edit_project_settings_json(
    base_bytes: &[u8],
    set: &[(&str, Value)],
    remove: &[&str],
) -> Vec<u8> {
    let mut map: Map<String, Value> = serde_json::from_slice(base_bytes).unwrap();
    for key in remove {
        map.remove(*key);
    }
    for (key, value) in set {
        map.insert((*key).to_owned(), value.clone());
    }
    serde_json::to_vec_pretty(&Value::Object(map)).unwrap()
}

pub(super) fn write_edited_presets(
    cwd: &Path,
    process_set: &[(&str, Value)],
    process_remove: &[&str],
) {
    let dir = repo_root().join(STL_DIR);
    for name in ["machine.json", "filament.json"] {
        fs::copy(dir.join(name), cwd.join(name)).unwrap();
    }
    let mut proc_map: Map<String, Value> =
        serde_json::from_slice(&fs::read(dir.join("process.json")).unwrap()).unwrap();
    for key in process_remove {
        proc_map.remove(*key);
    }
    for (key, value) in process_set {
        proc_map.insert((*key).to_owned(), value.clone());
    }
    fs::write(
        cwd.join("process.json"),
        serde_json::to_vec_pretty(&Value::Object(proc_map)).unwrap(),
    )
    .unwrap();
}

pub(super) fn run_both(
    runner: &OrcaRunner,
    root: &Path,
    argv: &[OsString],
    report_rel: &str,
    setup: impl Fn(&Path),
) -> (RunOutcome, RunOutcome) {
    let native = run_one((runner.bin(), "native"), root, argv, report_rel, &setup);
    let ares = run_one(
        (Path::new(env!("CARGO_BIN_EXE_ares")), "ares"),
        root,
        argv,
        report_rel,
        &setup,
    );
    (native, ares)
}

fn run_one(
    (bin, engine): (&Path, &str),
    root: &Path,
    argv: &[OsString],
    report_rel: &str,
    setup: &impl Fn(&Path),
) -> RunOutcome {
    let cwd = root.join("cwd");
    let _ = fs::remove_dir_all(&cwd);
    fs::create_dir_all(&cwd).unwrap();
    setup(&cwd);
    let output: Output = cli_run(bin, root, engine, argv);
    let saved_cwd = root.join(engine).join("cwd");
    let root_text = root.display().to_string();
    let stderr = String::from_utf8_lossy(&output.stderr)
        .replace(&saved_cwd.display().to_string(), "<CWD>")
        .replace(&cwd.display().to_string(), "<CWD>")
        .replace(&root_text, "<ROOT>");
    let report_path = saved_cwd.join(report_rel);
    let result_json = report_path.exists().then(|| {
        let raw = fs::read(&report_path).unwrap();
        let norm = result_comparison_bytes(&raw);
        String::from_utf8_lossy(&norm)
            .replace(&saved_cwd.display().to_string(), "<CWD>")
            .replace(&cwd.display().to_string(), "<CWD>")
            .replace(&root_text, "<ROOT>")
    });
    RunOutcome {
        code: output.status.code(),
        stderr,
        result_json,
        cwd: saved_cwd,
    }
}

pub(super) fn read_json_map(path: &Path) -> BTreeMap<String, Value> {
    serde_json::from_slice(&fs::read(path).unwrap()).unwrap()
}

pub(super) fn normalize_stderr_warnings(stderr: &str) -> Vec<String> {
    stderr
        .lines()
        .filter(|line| {
            line.starts_with("warning: ") || line.contains("Param values in 3mf/config error")
        })
        .map(str::to_owned)
        .collect()
}
