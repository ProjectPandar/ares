//! Shared helpers for `cli_downward_default_targets.rs`.

use std::{
    ffi::OsString,
    fs,
    io::{Read, Write},
    path::{Path, PathBuf},
    process::Output,
};

use serde_json::{Map, Value, json};

use crate::{
    artifacts,
    case_support::{cli_inventory as inventory, cli_run as run},
    native_environment,
    native_wall_clock::result_comparison_bytes,
    runner::{OrcaRunner, repo_root},
};

const MISSING_SETTING: &str = "operator(): can not find setting file: ";
const DEFAULT_TAIL: &str = "/profiles/BBL/machine_full/Bambu Lab A1 mini 0.4 nozzle.json\n";

pub(super) fn path(relative: &str) -> String {
    repo_root().join(relative).to_str().unwrap().to_owned()
}

pub(super) fn stock(model: &str) -> String {
    path(&format!(
        "tests/parity/adaptive-cubic-bodies/{model}-stock.3mf"
    ))
}

pub(super) fn machine_fixture(root: &Path) -> String {
    let source = fs::read(path("tests/parity/bbl-explicit-settings/machine.json")).unwrap();
    let mut machine: Value = serde_json::from_slice(&source).unwrap();
    machine["printable_area"] = json!(["0x0", "300x0", "300x300", "0x300"]);
    let dest = root.join("machine.json");
    fs::write(&dest, serde_json::to_vec(&machine).unwrap()).unwrap();
    dest.to_str().unwrap().to_owned()
}

pub(super) fn fixture(prefix: &str) -> PathBuf {
    tempfile::Builder::new()
        .prefix(prefix)
        .tempdir_in(artifacts::root_from_env().unwrap())
        .unwrap()
        .keep()
}

pub(super) fn argv(parts: &[&str]) -> Vec<OsString> {
    parts.iter().map(OsString::from).collect()
}

pub(super) fn engine() -> Option<OrcaRunner> {
    let runner = OrcaRunner::from_env().unwrap();
    if runner.is_none() {
        native_environment::skipped("downward default list Native unavailable");
    }
    runner
}

pub(super) fn pair(
    runner: &OrcaRunner,
    root: &Path,
    (native_argv, ares_argv): (&[OsString], &[OsString]),
) -> (Output, Output, PathBuf, PathBuf) {
    let native = run(runner.bin(), root, "native", native_argv);
    let ares = run(
        Path::new(env!("CARGO_BIN_EXE_ares")),
        root,
        "ares",
        ares_argv,
    );
    (native, ares, root.join("native/cwd"), root.join("ares/cwd"))
}

fn resources_root(stderr: &[u8]) -> String {
    let text = std::str::from_utf8(stderr).unwrap();
    let rest = text
        .strip_prefix(MISSING_SETTING)
        .unwrap_or_else(|| panic!("missing-setting prefix: {text:?}"));
    let root = rest
        .strip_suffix(DEFAULT_TAIL)
        .unwrap_or_else(|| panic!("default machine_full tail: {text:?}"));
    assert!(
        Path::new(root)
            .join("profiles/BBL/cli_config.json")
            .is_file(),
        "not a live resources root: {root}"
    );
    root.to_owned()
}

pub(super) fn assert_default_failure(
    (native, ares): (&Output, &Output),
    (native_cwd, ares_cwd): (&Path, &Path),
) {
    assert_eq!(native.status.code(), Some(253));
    assert_eq!(ares.status.code(), native.status.code());
    assert_eq!(ares.stdout, native.stdout);
    let native_root = resources_root(&native.stderr);
    let ares_root = resources_root(&ares.stderr);
    // The engine-owned resources root prefix is the only permitted stderr
    // difference; the `/profiles/BBL/machine_full/...` tail is byte-equal.
    assert_eq!(
        &native.stderr[MISSING_SETTING.len() + native_root.len()..],
        &ares.stderr[MISSING_SETTING.len() + ares_root.len()..]
    );
    assert_eq!(inventory(ares_cwd), inventory(native_cwd));
}

pub(super) fn assert_report_equal(native_cwd: &Path, ares_cwd: &Path) -> (Value, Value) {
    let native_bytes = fs::read(native_cwd.join("out/result.json")).unwrap();
    let ares_bytes = fs::read(ares_cwd.join("out/result.json")).unwrap();
    assert!(
        result_comparison_bytes(&ares_bytes) == result_comparison_bytes(&native_bytes),
        "complete report differs"
    );
    (
        serde_json::from_slice(&native_bytes).unwrap(),
        serde_json::from_slice(&ares_bytes).unwrap(),
    )
}

pub(super) fn assert_failure_report(native_cwd: &Path, ares_cwd: &Path) {
    let (native, ares) = assert_report_equal(native_cwd, ares_cwd);
    assert_eq!(native["return_code"], json!(-3));
    assert_eq!(
        native["error_string"],
        json!("The input files to the slicer are not found.")
    );
    assert_eq!(native["plate_index"], json!(0));
    assert_eq!(native["layer_height"], json!(0.0));
    assert_eq!(native["wall_loops"], json!(0));
    assert_eq!(native["sparse_infill_density"], json!(0.0));
    assert!(native.get("downward_compatible_machine").is_none());
    assert!(ares.get("downward_compatible_machine").is_none());
    assert!(
        native["upward_compatible_machine"]
            .as_array()
            .is_some_and(|machines| !machines.is_empty())
    );
}

pub(super) fn default_failure_case(
    runner: &OrcaRunner,
    root: &Path,
    native_argv: &[OsString],
    ares_argv: &[OsString],
) {
    let (native, ares, native_cwd, ares_cwd) = pair(runner, root, (native_argv, ares_argv));
    assert_default_failure((&native, &ares), (&native_cwd, &ares_cwd));
    assert_eq!(inventory(&native_cwd), ["out/", "out/result.json"]);
    assert_eq!(inventory(&ares_cwd), ["out/", "out/result.json"]);
    assert_failure_report(&native_cwd, &ares_cwd);
}

fn rewrite_settings(carrier: &Path, dest: &Path, edit: impl FnOnce(&mut Map<String, Value>)) {
    let mut input = zip::ZipArchive::new(fs::File::open(carrier).unwrap()).unwrap();
    let mut output = zip::ZipWriter::new(fs::File::create(dest).unwrap());
    let mut edit = Some(edit);
    let mut edited = false;
    for index in 0..input.len() {
        let mut member = input.by_index(index).unwrap();
        let mut bytes = Vec::new();
        member.read_to_end(&mut bytes).unwrap();
        if member.name() == "Metadata/project_settings.config" {
            let mut settings: Value = serde_json::from_slice(&bytes).unwrap();
            let edit = edit.take().expect("one settings member");
            edit(settings.as_object_mut().unwrap());
            bytes = serde_json::to_vec(&settings).unwrap();
            edited = true;
        }
        output
            .start_file(
                member.name(),
                zip::write::SimpleFileOptions::DEFAULT.compression_method(member.compression()),
            )
            .unwrap();
        output.write_all(&bytes).unwrap();
    }
    output.finish().unwrap();
    assert!(edited, "embedded settings: {carrier:?}");
}

pub(super) fn edited_case(
    runner: &OrcaRunner,
    (root, source): (&Path, &Path),
    (label, edit): (&str, impl FnOnce(&mut Map<String, Value>)),
) {
    let case_root = root.join(label);
    fs::create_dir_all(&case_root).unwrap();
    let input = case_root.join("edited.3mf");
    rewrite_settings(source, &input, edit);
    let args = argv(&[
        "--slice",
        "1",
        "--outputdir",
        "out",
        "--downward-check",
        input.to_str().unwrap(),
    ]);
    let (native, ares, native_cwd, ares_cwd) = pair(runner, &case_root, (&args, &args));
    assert_eq!(native.status.code(), Some(0), "{label}");
    assert_eq!(ares.status.code(), Some(0), "{label}");
    assert_eq!(ares.stdout, native.stdout, "{label}");
    assert_eq!(ares.stderr, native.stderr, "{label}");
    assert_eq!(inventory(&ares_cwd), inventory(&native_cwd), "{label}");
    let (native_report, ares_report) = assert_report_equal(&native_cwd, &ares_cwd);
    assert!(
        native_report.get("downward_compatible_machine").is_none(),
        "{label}"
    );
    assert!(
        ares_report.get("downward_compatible_machine").is_none(),
        "{label}"
    );
}
