//! Shared Native-vs-Ares command comparison for the second reader round.

use std::{
    fs,
    io::{Cursor, Read, Write},
    path::{Path, PathBuf},
    process::Command,
};

use serde_json::Value;

use crate::{
    OrcaRunner, golden,
    runner::stages::{self, Stage},
};

pub(crate) const X1C_PROJECT: &[u8] =
    include_bytes!("../../../../../tests/parity/adaptive-cubic-bodies/x1c-stock.3mf");
pub(crate) const CUBE_STL: &[u8] = include_bytes!("../../../../../tests/parity/cube10.stl");
pub(crate) const MACHINE_JSON: &[u8] =
    include_bytes!("../../../../../tests/parity/bbl-explicit-settings/machine.json");
pub(crate) const PROCESS_JSON: &[u8] =
    include_bytes!("../../../../../tests/parity/bbl-explicit-settings/process.json");
pub(crate) const PLA_JSON: &[u8] =
    include_bytes!("../../../../../tests/parity/bbl-explicit-settings/pla.json");

pub(crate) struct Case {
    pub(crate) root: PathBuf,
    pub(crate) native_code: Option<i32>,
}

pub(crate) fn runner() -> Option<OrcaRunner> {
    OrcaRunner::from_env().unwrap()
}

pub(crate) fn run_both(
    label: &str,
    runner: &OrcaRunner,
    prepare: impl FnOnce(&Path),
    template: &[&str],
) -> Case {
    let root = tempfile::Builder::new()
        .prefix(&format!("todo649-{label}-"))
        .tempdir_in(crate::artifacts::root_from_env().unwrap())
        .unwrap()
        .keep();
    prepare(&root);
    for name in ["native-out", "ares-out"] {
        fs::create_dir(root.join(name)).unwrap();
    }
    let native_args = instantiate(template, "native-out", "native-s.json");
    let native = stages::run_live(runner.bin(), native_args, Stage::Slice, &root);
    let (native_code, native_stdout, native_stderr) = native_output(&root, native);
    let mut ares_args = instantiate(template, "ares-out", "ares-s.json");
    if let Some(catalog) = std::env::var_os("ARES_PARITY_PROJECT_PRESET_CATALOG") {
        let native_dir = PathBuf::from(catalog)
            .parent()
            .map(|parent| parent.join("native"));
        if let Some(native_dir) = native_dir.filter(|dir| dir.join("system").is_dir()) {
            ares_args.splice(
                0..0,
                [
                    "--datadir".to_owned(),
                    native_dir.to_string_lossy().into_owned(),
                ],
            );
        }
    }
    let output = Command::new(env!("CARGO_BIN_EXE_ares"))
        .current_dir(&root)
        .args(&ares_args)
        .output()
        .unwrap();
    assert_eq!(
        output.status.code(),
        native_code,
        "{label}: exit code; {root:?}"
    );
    assert_eq!(output.stdout, native_stdout, "{label}: stdout; {root:?}");
    assert_eq!(output.stderr, native_stderr, "{label}: stderr; {root:?}");

    compare_optional(
        label,
        &root,
        "native-out/result.json",
        "ares-out/result.json",
        |native, actual| {
            assert_eq!(
                crate::native_wall_clock::result_comparison_bytes(actual),
                crate::native_wall_clock::result_comparison_bytes(native),
                "{label}: result.json; {root:?}"
            );
        },
    );
    compare_optional(
        label,
        &root,
        "native-s.json",
        "ares-s.json",
        |native, actual| {
            let native: Value = serde_json::from_slice(native).unwrap();
            let actual: Value = serde_json::from_slice(actual).unwrap();
            assert_eq!(actual, native, "{label}: settings; {root:?}");
        },
    );
    compare_optional(
        label,
        &root,
        "native-out/plate_1.gcode",
        "ares-out/plate_1.gcode",
        |native, actual| {
            assert!(
                golden::compare_ordered_bytes_generator_only(native, actual).is_ok(),
                "{label}: G-code; {root:?}"
            );
        },
    );
    Case { root, native_code }
}

fn instantiate(template: &[&str], out: &str, settings: &str) -> Vec<String> {
    template
        .iter()
        .map(|word| word.replace("{out}", out).replace("{settings}", settings))
        .collect()
}

fn native_output(
    root: &Path,
    result: Result<(), stages::StageError>,
) -> (Option<i32>, Vec<u8>, Vec<u8>) {
    let code = match result {
        Ok(()) => Some(0),
        Err(error) if error.kind == stages::FailureKind::Process => {
            error.captured.as_ref().unwrap().code
        }
        Err(error) => panic!("Native spawn failed: {error}; {root:?}"),
    };
    let directory = fs::read_dir(root)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .find(|path| {
            path.file_name()
                .unwrap()
                .to_string_lossy()
                .starts_with("command-")
        })
        .unwrap();
    (
        code,
        fs::read(directory.join("stdout.bin")).unwrap(),
        fs::read(directory.join("stderr.bin")).unwrap(),
    )
}

fn compare_optional(
    label: &str,
    root: &Path,
    native_rel: &str,
    ares_rel: &str,
    compare: impl FnOnce(&[u8], &[u8]),
) {
    let native_path = root.join(native_rel);
    let ares_path = root.join(ares_rel);
    match (native_path.is_file(), ares_path.is_file()) {
        (true, true) => compare(
            &fs::read(native_path).unwrap(),
            &fs::read(ares_path).unwrap(),
        ),
        (false, false) => {}
        (native, ares) => panic!(
            "{label}: output existence differs native={native} ares={ares} ({native_rel}, {ares_rel}); {root:?}"
        ),
    }
}

pub(crate) fn rewrite_project(key: &str, value: &Value) -> Vec<u8> {
    let mut input = zip::ZipArchive::new(Cursor::new(X1C_PROJECT)).unwrap();
    let mut output = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for index in 0..input.len() {
        let mut member = input.by_index(index).unwrap();
        let mut bytes = Vec::new();
        member.read_to_end(&mut bytes).unwrap();
        if member.name() == "Metadata/project_settings.config" {
            let mut settings: Value = serde_json::from_slice(&bytes).unwrap();
            settings[key] = value.clone();
            bytes = serde_json::to_vec(&settings).unwrap();
        }
        output
            .start_file(
                member.name(),
                zip::write::SimpleFileOptions::DEFAULT.compression_method(member.compression()),
            )
            .unwrap();
        output.write_all(&bytes).unwrap();
    }
    output.finish().unwrap().into_inner()
}

pub(crate) fn write_presets(root: &Path, patch: impl FnOnce(&mut Value, &mut Value, &mut Value)) {
    let mut machine: Value = serde_json::from_slice(MACHINE_JSON).unwrap();
    let mut process: Value = serde_json::from_slice(PROCESS_JSON).unwrap();
    let mut pla: Value = serde_json::from_slice(PLA_JSON).unwrap();
    patch(&mut machine, &mut process, &mut pla);
    for (name, value) in [
        ("machine.json", &machine),
        ("process.json", &process),
        ("pla.json", &pla),
    ] {
        fs::write(root.join(name), serde_json::to_vec(value).unwrap()).unwrap();
    }
    fs::write(root.join("cube10.stl"), CUBE_STL).unwrap();
}

pub(crate) const PRESET_TEMPLATE: &[&str] = &[
    "--debug",
    "0",
    "--outputdir",
    "{out}",
    "--load-settings",
    "machine.json;process.json",
    "--load-filaments",
    "pla.json",
    "--export-settings",
    "{settings}",
    "--slice",
    "1",
    "cube10.stl",
];

pub(crate) const PROJECT_TEMPLATE: &[&str] = &[
    "--debug",
    "0",
    "--outputdir",
    "{out}",
    "--export-settings",
    "{settings}",
    "--slice",
    "1",
    "in.3mf",
];
