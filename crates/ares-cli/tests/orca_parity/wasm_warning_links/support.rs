//! Public WASM validation failures carry the Native link target and the
//! warnings collected before the first error (`Plater.cpp:11519-11521,
//! 22931-22932`; `Print.cpp:1972-1985`).
use crate::runner::native_command::Command;
use std::io::{Cursor, Read, Write};
use std::path::{Path, PathBuf};

use ares_wasm::{SliceFailure, slice_project_plate_processed_with_catalog_failure_bytes};
use serde_json::Value;

use crate::native_environment;

pub(super) const CANTILEVER: &str = "tests/parity/ordered-slicing-warnings/cantilever-with-gap.3mf";
pub(super) const BELT_FIRST: &str = "tests/parity/belt-brim-fallback/auto-brim-on-first-plate.3mf";
pub(super) const BELT_BOTH: &str = "tests/parity/belt-brim-fallback/auto-brim-on-both-plates.3mf";
pub(super) const SEQUENTIAL_CLOSE: &str = "tests/parity/validation/sequential-clearance/close.3mf";
pub(super) const TWO_OBJECTS: &str = "tests/parity/bbl-layer-object-labels/two-object.3mf";

pub(super) fn repo() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

pub(super) fn catalog() -> String {
    std::env::var("ARES_PARITY_PROJECT_PRESET_CATALOG")
        .ok()
        .and_then(|path| std::fs::read_to_string(path).ok())
        .unwrap_or_else(|| r#"{"vendors":[],"imports":[]}"#.to_owned())
}

pub(super) fn artifact_root() -> PathBuf {
    let root = native_environment::value("ARES_PARITY_ARTIFACT_ROOT")
        .map(PathBuf::from)
        .unwrap_or_else(|| std::env::temp_dir().join("ares-wasm-warning-links"));
    std::fs::create_dir_all(&root).unwrap();
    root
}

pub(super) fn temp_path(name: &str) -> PathBuf {
    let root = tempfile::Builder::new()
        .prefix("warning-links-")
        .tempdir_in(artifact_root())
        .unwrap()
        .keep();
    root.join(name)
}

pub(super) fn slice_output(
    input: &[u8],
    plate: u32,
) -> Result<ares_wasm::SliceOutput, SliceFailure> {
    tokio::runtime::Builder::new_current_thread()
        .build()
        .unwrap()
        .block_on(slice_project_plate_processed_with_catalog_failure_bytes(
            input.to_vec(),
            Some(plate),
            None,
            Some(&catalog()),
        ))
}

pub(super) fn slice_warnings(input: &[u8], plate: u32) -> Vec<Value> {
    let mut output = slice_output(input, plate).unwrap();
    let warnings: Vec<Value> = serde_json::from_str(&output.warnings()).unwrap();
    output.take_gcode();
    warnings
}

pub(super) fn slice_failure(input: &[u8], plate: u32) -> SliceFailure {
    match slice_output(input, plate) {
        Ok(mut output) => {
            output.take_gcode();
            panic!("slice unexpectedly succeeded");
        }
        Err(error) => error,
    }
}

pub(super) fn patch_member(
    input: &[u8],
    member: &str,
    change: impl FnOnce(Vec<u8>) -> Vec<u8>,
) -> Vec<u8> {
    let mut archive = zip::ZipArchive::new(Cursor::new(input)).unwrap();
    let mut output = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let mut changed = false;
    let mut change = Some(change);
    for index in 0..archive.len() {
        let mut entry = archive.by_index(index).unwrap();
        let name = entry.name().to_owned();
        let mut bytes = Vec::new();
        entry.read_to_end(&mut bytes).unwrap();
        if name == member {
            bytes = (change.take().unwrap())(bytes);
            changed = true;
        }
        output
            .start_file(
                name,
                zip::write::SimpleFileOptions::default().compression_method(entry.compression()),
            )
            .unwrap();
        output.write_all(&bytes).unwrap();
    }
    assert!(changed, "member {member} not found");
    output.finish().unwrap().into_inner()
}

pub(super) fn patch_config(input: &[u8], change: impl FnOnce(&mut Value)) -> Vec<u8> {
    patch_member(input, "Metadata/project_settings.config", |bytes| {
        let mut config: Value = serde_json::from_slice(&bytes).unwrap();
        change(&mut config);
        serde_json::to_vec(&config).unwrap()
    })
}

pub(super) fn patch_text(
    input: &[u8],
    member: &str,
    change: impl FnOnce(String) -> String,
) -> Vec<u8> {
    patch_member(input, member, |bytes| {
        change(String::from_utf8(bytes).unwrap()).into_bytes()
    })
}

pub(super) fn scene_metadata(input: &[u8]) -> Value {
    let scene = ares_wasm::scene_from_bytes(input).unwrap();
    serde_json::from_str(&scene.metadata()).unwrap()
}

pub(super) fn scene_object_by_name(metadata: &Value, name: &str) -> (u32, String) {
    let object = metadata["objects"]
        .as_array()
        .unwrap()
        .iter()
        .find(|object| object["name"] == name)
        .unwrap();
    (
        object["id"].as_u64().unwrap() as u32,
        object["name"].as_str().unwrap().to_owned(),
    )
}

pub(super) fn scene_plate_object(metadata: &Value, plate: usize) -> (u32, String) {
    let plate = &metadata["plates"][plate];
    let object_id = plate["instances"][0][0].as_u64().unwrap() as u32;
    let object = metadata["objects"]
        .as_array()
        .unwrap()
        .iter()
        .find(|object| object["id"].as_u64().unwrap() as u32 == object_id)
        .unwrap();
    (object_id, object["name"].as_str().unwrap().to_owned())
}

pub(super) fn allowed_cpu() -> Option<String> {
    if let Ok(cpu) = std::env::var("ORCA_REPLAY_CPU") {
        return Some(cpu);
    }
    let status = std::fs::read_to_string("/proc/self/status").ok()?;
    let line = status
        .lines()
        .find(|line| line.starts_with("Cpus_allowed_list:"))?;
    line.split_whitespace()
        .nth(1)?
        .split(',')
        .next()?
        .split('-')
        .next()
        .map(str::to_owned)
}

pub(super) struct NativeOutcome {
    pub(super) stderr: String,
    pub(super) validation: Vec<String>,
}

pub(super) fn native_outcome(path: &Path, plate: u32) -> Option<NativeOutcome> {
    let bin = native_environment::value("ARES_ORCA_BIN")?;
    native_environment::value("ARES_ORCA_RESOURCES_DIR")?;
    let root = tempfile::Builder::new()
        .prefix("warning-links-native-")
        .tempdir_in(artifact_root())
        .unwrap()
        .keep();
    let cwd = root.join("cwd");
    std::fs::create_dir_all(cwd.join("out")).unwrap();
    let appdir = crate::orca_job_appdir::job_appdir(root.join("app"));
    let mut command = Command::new(&bin);
    command
        .current_dir(&cwd)
        .env("ORCA_JOB_APPDIR", &appdir)
        .env("ORCA_250_JOB_APPDIR", &appdir)
        .env("ORCA_REPLAY_SEED", "0")
        .env("LC_ALL", "C")
        .arg("--debug")
        .arg("2")
        .arg("--outputdir")
        .arg("out");
    if let Some(cpu) = allowed_cpu() {
        command.env("ORCA_REPLAY_CPU", cpu);
    }
    let output = command
        .arg("--slice")
        .arg(plate.to_string())
        .arg(path)
        .output()
        .unwrap();
    let log = std::fs::read_to_string(cwd.join("00000.log")).unwrap_or_default();
    let validation = log
        .lines()
        .filter_map(|line| line.strip_prefix("got warnings: "))
        .map(str::to_owned)
        .collect();
    Some(NativeOutcome {
        stderr: String::from_utf8_lossy(&output.stderr)
            .trim_end()
            .to_owned(),
        validation,
    })
}
