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
    artifacts, case_support::cli_run, native_wall_clock::result_comparison_bytes,
    runner::OrcaRunner,
};

mod absent_self_index;
mod cli_costrings;
mod empty_bed_arrange;
mod flow_spacing;
mod legacy_array;
mod load_settings_order;
mod preset_array_export;
mod preset_bed_variant_edges;
mod preset_edge_values;
mod preset_edge_values_cases;
mod preset_edge_values_extra;
mod preset_legacy_order;
mod preset_wrong_array;
mod spiral_reduction_config_block;
mod spiral_retract_config_block;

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

pub(super) fn edit_project_settings_json(base_bytes: &[u8], set: &[(&str, Value)]) -> Vec<u8> {
    let mut map: Map<String, Value> = serde_json::from_slice(base_bytes).unwrap();
    for (key, value) in set {
        map.insert((*key).to_owned(), value.clone());
    }
    serde_json::to_vec_pretty(&Value::Object(map)).unwrap()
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
