#![cfg(target_os = "linux")]

use std::{ffi::OsString, fs, path::Path};

use serde_json::Value;

use super::cli_no_check::{inventory, run};
use crate::{artifacts, runner::OrcaRunner};

const SEAM_REAR: &[u8] = include_bytes!("../../../../tests/parity/seam-paint/k1-rear.3mf");
const SEAM_PLAIN: &[u8] = include_bytes!("../../../../tests/parity/seam-paint/k1-plain.3mf");
const FUZZY_PAINTED: &[u8] =
    include_bytes!("../../../../tests/parity/painted-fuzzy/stock-fuzzy-painted-face.3mf");
const PAINTED_GRADIENT: &[u8] =
    include_bytes!("../../../../tests/parity/mixed-filament-runtime/painted-gradient.3mf");
const SPLIT_BEAM: &[u8] =
    include_bytes!("../../../../tests/parity/painted-beam/painted-split-beam-on.3mf");
const SPLIT_CUT: &[u8] = include_bytes!(
    "../../../../tests/parity/validation/brim_support_and_painted_ears/outer-inner.3mf"
);
const HOLE_STL: &[u8] = include_bytes!("../../../../tests/parity/arachne/hole.stl");
const TINY_CUBE: &[u8] =
    include_bytes!("../../../../tests/parity/inspect-paint-tiny/tiny-cube.stl");

#[test]
fn cli_inspect_paint_reports_seam_paint_summary() {
    compare_summary("seam-rear", "k1-rear.3mf", SEAM_REAR, 2);
}

#[test]
fn cli_inspect_paint_reports_unpainted_control() {
    compare_summary("seam-plain", "k1-plain.3mf", SEAM_PLAIN, 0);
}

#[test]
fn cli_inspect_paint_reports_fuzzy_skin_paint() {
    compare_summary(
        "fuzzy-painted",
        "stock-fuzzy-painted-face.3mf",
        FUZZY_PAINTED,
        2,
    );
}

#[test]
fn cli_inspect_paint_reports_mmu_segmentation() {
    compare_summary(
        "painted-gradient",
        "painted-gradient.3mf",
        PAINTED_GRADIENT,
        2,
    );
}

#[test]
fn cli_inspect_paint_reports_multiple_paint_states() {
    compare_summary("split-beam", "painted-split-beam-on.3mf", SPLIT_BEAM, 10);
}

#[test]
fn cli_inspect_paint_reports_fractional_number_forms() {
    let (root, native, ares) = compare_summary_inputs(
        "outer-inner",
        "outer-inner.3mf".into(),
        SPLIT_CUT,
        &["--inspect-paint".into()],
    );
    assert!(
        has_fractional_number(&serde_json::from_slice(&native.stdout).unwrap()),
        "fixture must carry a non-integral number: {root:?}"
    );
    assert_eq!(ares.stdout, native.stdout, "inspect JSON differs: {root:?}");
}

#[test]
fn cli_inspect_paint_reports_exponent_number_forms() {
    let (root, native, ares) = compare_summary_inputs(
        "tiny-cube",
        "tiny-cube.stl".into(),
        TINY_CUBE,
        &["--inspect-paint".into()],
    );
    assert!(
        native.stdout.windows(4).any(|w| w == b"e-05"),
        "fixture must carry an exponent-form number: {root:?}"
    );
    assert_eq!(ares.stdout, native.stdout, "inspect JSON differs: {root:?}");
}

#[test]
fn cli_inspect_paint_replaces_invalid_filename_bytes() {
    use std::os::unix::ffi::OsStringExt;
    let mut filename = OsString::from("bad");
    filename.push(OsString::from_vec(vec![0xFF, 0xFE, 0x80]));
    filename.push("name.stl");
    let (_root, native, ares) = compare_summary_inputs(
        "invalid-name",
        filename,
        TINY_CUBE,
        &["--inspect-paint".into()],
    );
    assert_eq!(ares.stdout, native.stdout, "inspect JSON differs");
    assert_eq!(ares.status.code(), native.status.code());
}

#[test]
fn cli_inspect_paint_reports_direct_stl_without_paint() {
    compare_summary("hole-stl", "hole.stl", HOLE_STL, 0);
}

#[test]
fn cli_inspect_paint_false_still_inspects() {
    let (_root, native, ares) = compare_summary_inputs(
        "equals-false",
        "k1-rear.3mf".into(),
        SEAM_REAR,
        &["--inspect-paint=false".into()],
    );
    assert_eq!(ares.stdout, native.stdout, "inspect JSON differs");
}

#[test]
fn cli_inspect_paint_rejects_incompatible_slice_action() {
    compare_rejection(
        "incompatible-slice",
        SEAM_REAR,
        "k1-rear.3mf",
        &["--inspect-paint", "--slice", "1"],
        "--inspect-paint cannot be combined with --slice\n",
    );
}

#[test]
fn cli_inspect_paint_rejects_missing_input() {
    compare_rejection(
        "missing-input",
        &[],
        "unused.3mf",
        &["--inspect-paint"],
        "--inspect-paint needs an input file or --load-assemble-list\n",
    );
}

fn compare_summary(name: &str, filename: &str, input: &[u8], painted_total: u64) {
    let (root, native, ares) =
        compare_summary_inputs(name, filename.into(), input, &["--inspect-paint".into()]);
    let summary: Value = serde_json::from_slice(&native.stdout).unwrap();
    assert_eq!(
        summary["summary"]["painted_facets_total"], painted_total,
        "Native painted total: {root:?}"
    );
    assert_eq!(ares.stdout, native.stdout, "inspect JSON differs: {root:?}");
    assert_eq!(ares.stderr, native.stderr, "stderr differs: {root:?}");
    assert_eq!(ares.status.code(), native.status.code(), "{root:?}");
    assert_result_code(
        &root.join("native/cwd/result.json"),
        &root.join("ares/cwd/result.json"),
    );
}

fn compare_summary_inputs(
    name: &str,
    filename: OsString,
    input: &[u8],
    flags: &[OsString],
) -> (
    std::path::PathBuf,
    std::process::Output,
    std::process::Output,
) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        panic!("Native oracle required for inspect-paint comparison");
    };
    let root = root(name);
    let input_path = root.join(filename);
    fs::write(&input_path, input).unwrap();
    let mut args = flags.to_vec();
    args.push(input_path.into_os_string());
    let native = run(runner.bin(), &root, "native", &args);
    let ares = run(Path::new(env!("CARGO_BIN_EXE_ares")), &root, "ares", &args);
    assert_eq!(native.status.code(), Some(0), "{root:?}");
    assert_eq!(native.stderr, b"", "{root:?}");
    (root, native, ares)
}

fn compare_rejection(
    name: &str,
    input: &[u8],
    filename: &str,
    args: &[&str],
    expected_stderr: &str,
) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        panic!("Native oracle required for inspect-paint comparison");
    };
    let root = root(name);
    let input_path = root.join(filename);
    if !input.is_empty() {
        fs::write(&input_path, input).unwrap();
    }
    let mut argv = args
        .iter()
        .map(|arg| OsString::from(*arg))
        .collect::<Vec<OsString>>();
    if !input.is_empty() {
        argv.push(input_path.to_string_lossy().into_owned().into());
    }
    let native = run(runner.bin(), &root, "native", &argv);
    let ares = run(Path::new(env!("CARGO_BIN_EXE_ares")), &root, "ares", &argv);

    assert_eq!(native.status.code(), Some(254), "{root:?}");
    assert_eq!(native.stderr, expected_stderr.as_bytes(), "{root:?}");
    assert_eq!(inventory(&root.join("native/cwd")), ["out/", "result.json"]);
    let report: Value =
        serde_json::from_slice(&fs::read(root.join("native/cwd/result.json")).unwrap()).unwrap();
    assert_eq!(report["return_code"], -2, "{root:?}");
    assert_eq!(ares.status.code(), native.status.code(), "{root:?}");
    assert_eq!(ares.stdout, native.stdout, "stdout differs: {root:?}");
    assert_eq!(ares.stderr, native.stderr, "stderr differs: {root:?}");
    assert_eq!(
        inventory(&root.join("ares/cwd")),
        ["out/", "result.json"],
        "{root:?}"
    );
}

fn assert_result_code(native: &Path, ares: &Path) {
    let native: Value = serde_json::from_slice(&fs::read(native).unwrap()).unwrap();
    let ares: Value = serde_json::from_slice(&fs::read(ares).unwrap()).unwrap();
    assert_eq!(ares["return_code"], native["return_code"]);
    assert_eq!(ares["error_string"], native["error_string"]);
}

fn has_fractional_number(value: &Value) -> bool {
    match value {
        Value::Number(number) => number.as_f64().is_some_and(|number| number.fract() != 0.0),
        Value::Array(items) => items.iter().any(has_fractional_number),
        Value::Object(fields) => fields.values().any(has_fractional_number),
        _ => false,
    }
}

fn root(name: &str) -> std::path::PathBuf {
    tempfile::Builder::new()
        .prefix(&format!("cli-inspect-paint-{name}-"))
        .tempdir_in(artifacts::root_from_env().unwrap())
        .unwrap()
        .keep()
}
