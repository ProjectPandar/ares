//! `GCode/PchipInterpolatorHelper.cpp:30-34`,
//! `GCode/SmallAreaInfillFlowCompensator.cpp:39-95`, `GCode.cpp:2548-2549,3578-3579`,
//! and `OrcaSlicer.cpp:7280-7285`: invalid small-area flow models are slicing
//! exceptions mapped to `-100` (POSIX 156) with applied-plate metadata.
#![cfg(target_os = "linux")]

use std::{
    ffi::OsString,
    fs,
    io::{Cursor, Read, Write},
    path::{Path, PathBuf},
};

use serde_json::{Value, json};

use super::{
    cli_no_check::{inventory, run},
    direct_stl_slice::normalized_gcode,
};
use crate::{native_wall_clock::result_comparison_bytes, runner::OrcaRunner};

const ARES: &str = env!("CARGO_BIN_EXE_ares");
const SETTINGS: &str = "Metadata/project_settings.config";
const ENABLE: &str = "small_area_infill_flow_compensation";
const MODEL: &str = "small_area_infill_flow_compensation_model";
const CONTROL: &[u8] = include_bytes!(
    "../../../../tests/parity/machine-acceleration-cache-rounding/stock-control.3mf"
);
const TWO_PLATES: &[u8] =
    include_bytes!("../../../../tests/parity/custom-gcode-overview/two-plates.3mf");

fn patched(base: &[u8], enabled: &str, model: &Value) -> Vec<u8> {
    let mut archive = zip::ZipArchive::new(Cursor::new(base)).unwrap();
    let mut writer = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for index in 0..archive.len() {
        let mut entry = archive.by_index(index).unwrap();
        let name = entry.name().to_owned();
        let mut bytes = Vec::new();
        entry.read_to_end(&mut bytes).unwrap();
        if name == SETTINGS {
            let mut settings: Value = serde_json::from_slice(&bytes).unwrap();
            settings[ENABLE] = json!(enabled);
            settings[MODEL] = model.clone();
            bytes = serde_json::to_vec(&settings).unwrap();
        }
        writer
            .start_file(name, zip::write::SimpleFileOptions::default())
            .unwrap();
        writer.write_all(&bytes).unwrap();
    }
    writer.finish().unwrap().into_inner()
}
struct Case<'a> {
    name: &'a str,
    base: &'a [u8],
    enabled: &'a str,
    model: Value,
    extra: &'a [&'a str],
    code: i32,
    stdout: &'a str,
    stderr: &'a str,
    files: &'a [&'a str],
}
fn run_case(case: &Case<'_>) -> PathBuf {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return PathBuf::new();
    };
    let root = tempfile::Builder::new()
        .prefix(&format!("native-saf-{}-", case.name))
        .tempdir_in(crate::artifacts::root_from_env().unwrap())
        .unwrap()
        .keep();
    let input = root.join("input.3mf");
    fs::write(&input, patched(case.base, case.enabled, &case.model)).unwrap();
    let mut argv: Vec<OsString> = ["--debug", "0", "--outputdir", "out"]
        .into_iter()
        .map(OsString::from)
        .collect();
    if !case.extra.contains(&"--slice") {
        argv.extend(["--slice", "1"].map(OsString::from));
    }
    argv.extend(case.extra.iter().map(OsString::from));
    argv.push(input.into_os_string());
    fs::write(root.join("argv.json"), serde_json::to_vec(&argv).unwrap()).unwrap();
    let native = run(runner.bin(), &root, "native", &argv);
    let ares = run(Path::new(ARES), &root, "ares", &argv);
    for (label, output) in [("native", &native), ("ares", &ares)] {
        assert_eq!(
            output.status.code(),
            Some(case.code),
            "{label} {}: {}",
            case.name,
            String::from_utf8_lossy(&output.stderr)
        );
        assert_eq!(
            std::str::from_utf8(&output.stdout).unwrap(),
            case.stdout,
            "{label} stdout {}",
            case.name
        );
        assert_eq!(
            std::str::from_utf8(&output.stderr).unwrap(),
            case.stderr,
            "{label} stderr {}",
            case.name
        );
    }
    let native_cwd = root.join("native/cwd");
    let ares_cwd = root.join("ares/cwd");
    assert_eq!(inventory(&native_cwd), case.files, "{}", case.name);
    assert_eq!(inventory(&ares_cwd), case.files, "{}", case.name);
    let native_result = fs::read(native_cwd.join("out/result.json")).unwrap();
    let ares_result = fs::read(ares_cwd.join("out/result.json")).unwrap();
    assert!(
        result_comparison_bytes(&ares_result) == result_comparison_bytes(&native_result),
        "complete result.json differs for {} at {root:?}",
        case.name
    );
    if case.files.contains(&"out/plate_1.gcode") {
        assert!(
            normalized_gcode(&ares_cwd.join("out/plate_1.gcode"))
                == normalized_gcode(&native_cwd.join("out/plate_1.gcode")),
            "complete G-code differs for {} at {root:?}",
            case.name
        );
    }
    root
}
#[test]
fn native_saf_invalid_model_witnesses_match() {
    let cases = [
        (
            "one-point",
            json!(["0,0"]),
            "Small Area Flow Compensation: Final compensation factor for small area infill flow compensation model must be 1.0\n",
        ),
        (
            "last-factor",
            json!(["0,0", "5,0.5", "20,0.9"]),
            "Small Area Flow Compensation: Final compensation factor for small area infill flow compensation model must be 1.0\n",
        ),
        (
            "bad-token",
            json!(["0,0", "bad"]),
            "Small Area Flow Compensation: Error parsing data point in small area infill compensation model: bad\n\n",
        ),
        (
            "first-nonzero",
            json!(["1,0", "5,1"]),
            "Small Area Flow Compensation: First extrusion length for small area infill compensation model must be 0\n",
        ),
        (
            "second-zero",
            json!(["0,0", "0,0.5", "10,1"]),
            "Small Area Flow Compensation: Only the first extrusion length for small area infill compensation model can be 0\n",
        ),
        (
            "lengths",
            json!(["0,0", "5,0.5", "5,0.6", "10,1"]),
            "Small Area Flow Compensation: Extrusion lengths for subsequent points must be increasing\n",
        ),
        (
            "factors",
            json!(["0,0", "5,0.5", "10,0.4", "20,1"]),
            "Small Area Flow Compensation: Flow compensation factors must strictly increase with extrusion length\n",
        ),
    ];
    for (name, model, stderr) in cases {
        let root = run_case(&Case {
            name,
            base: CONTROL,
            enabled: "1",
            model,
            extra: &[],
            code: 156,
            stdout: "run found error, return -100, exit...\n",
            stderr,
            files: &["out/", "out/result.json"],
        });
        if root.as_os_str().is_empty() {
            return;
        }
    }
}
#[test]
fn native_saf_parser_edges_match() {
    let parse = |line: &str| {
        format!(
            "Small Area Flow Compensation: Error parsing data point in small area infill compensation model: {line}\n\n"
        )
    };
    let pchip = "Input vectors must have the same size and contain at least two points.\n";
    let first = "Small Area Flow Compensation: First extrusion length for small area infill compensation model must be 0\n";
    let failure = ["out/", "out/result.json"];
    let success = ["out/", "out/plate_1.gcode", "out/result.json"];
    let bad_token_order = parse("bad");
    let overflow = parse("1e999,1");
    let underflow = parse("1e-999,1");
    let cases = [
        (
            "parse-beats-length",
            json!(["1,0", "bad"]),
            "1",
            failure.as_slice(),
            156,
            "run found error, return -100, exit...\n",
            bad_token_order.as_str(),
        ),
        (
            "bad-no-comma",
            json!(["bad"]),
            "1",
            failure.as_slice(),
            156,
            "run found error, return -100, exit...\n",
            bad_token_order.as_str(),
        ),
        (
            "number-no-comma",
            json!(["5"]),
            "1",
            failure.as_slice(),
            156,
            "run found error, return -100, exit...\n",
            pchip,
        ),
        (
            "one-point-pchip",
            json!(["0,1"]),
            "1",
            failure.as_slice(),
            156,
            "run found error, return -100, exit...\n",
            pchip,
        ),
        (
            "empty-vector",
            json!([""]),
            "1",
            failure.as_slice(),
            156,
            "run found error, return -100, exit...\n",
            pchip,
        ),
        (
            "blank-first-field",
            json!([" ,bad", "0,0", "5,1"]),
            "1",
            success.as_slice(),
            0,
            "",
            "",
        ),
        (
            "numeric-prefix-valid",
            json!(["0,0", "5abc,1"]),
            "1",
            success.as_slice(),
            0,
            "",
            "",
        ),
        (
            "numeric-prefix-length",
            json!(["5abc,0.5"]),
            "1",
            failure.as_slice(),
            156,
            "run found error, return -100, exit...\n",
            first,
        ),
        (
            "overflow",
            json!(["1e999,1"]),
            "1",
            failure.as_slice(),
            156,
            "run found error, return -100, exit...\n",
            overflow.as_str(),
        ),
        (
            "underflow",
            json!(["0,0", "1e-999,1"]),
            "1",
            failure.as_slice(),
            156,
            "run found error, return -100, exit...\n",
            underflow.as_str(),
        ),
        (
            "hex-length",
            json!(["0,0", "0x1p2,1"]),
            "1",
            success.as_slice(),
            0,
            "",
            "",
        ),
    ];
    for (name, model, enabled, files, code, stdout, stderr) in cases {
        let root = run_case(&Case {
            name,
            base: CONTROL,
            enabled,
            model,
            extra: &[],
            code,
            stdout,
            stderr,
            files,
        });
        if root.as_os_str().is_empty() {
            return;
        }
    }
}
#[test]
fn native_saf_option_off_and_earlier_errors_match() {
    let success = ["out/", "out/plate_1.gcode", "out/result.json"];
    let failure = ["out/", "out/result.json"];
    let root = run_case(&Case {
        name: "option-off",
        base: CONTROL,
        enabled: "0",
        model: json!(["bad"]),
        extra: &[],
        code: 0,
        stdout: "",
        stderr: "",
        files: &success,
    });
    if root.as_os_str().is_empty() {
        return;
    }
    let root = run_case(&Case {
        name: "missing-plate",
        base: CONTROL,
        enabled: "1",
        model: json!(["0,0", "bad"]),
        extra: &["--slice", "9"],
        code: 254,
        stdout: "run found error, return -2, exit...\n",
        stderr: "",
        files: &failure,
    });
    let report: Value =
        serde_json::from_slice(&fs::read(root.join("ares/cwd/out/result.json")).unwrap()).unwrap();
    assert_eq!(report["return_code"], -2);
    assert_eq!(report["error_string"], "Invalid parameters to the slicer.");
    let root = run_case(&Case {
        name: "two-plates",
        base: TWO_PLATES,
        enabled: "1",
        model: json!(["0,0", "bad"]),
        extra: &[],
        code: 156,
        stdout: "run found error, return -100, exit...\n",
        stderr: "Small Area Flow Compensation: Error parsing data point in small area infill compensation model: bad\n\n",
        files: &failure,
    });
    let _ = root;
}
#[test]
fn nan_length_is_typed_refusal() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = tempfile::Builder::new()
        .prefix("native-saf-nan-length-")
        .tempdir_in(crate::artifacts::root_from_env().unwrap())
        .unwrap()
        .keep();
    let input = root.join("input.3mf");
    fs::write(&input, patched(CONTROL, "1", &json!(["0,0", "nan,1"]))).unwrap();
    let argv: Vec<OsString> = ["--debug", "0", "--slice", "1", "--outputdir", "out"]
        .into_iter()
        .map(OsString::from)
        .chain([input.into_os_string()])
        .collect();
    let native = run(runner.bin(), &root, "native", &argv);
    let ares = run(Path::new(ARES), &root, "ares", &argv);
    // Native reaches std::sort on a NaN x-coordinate (strict-weak-order UB);
    // Ares refuses with a typed -100 error instead of porting the UB output.
    assert_eq!(native.status.code(), Some(0), "native witness at {root:?}");
    assert_eq!(ares.status.code(), Some(156), "ares at {root:?}");
    assert_eq!(
        std::str::from_utf8(&ares.stderr).unwrap(),
        "Small Area Flow Compensation: Non-finite extrusion length cannot be interpolated deterministically\n"
    );
    let ares_cwd = root.join("ares/cwd");
    assert_eq!(inventory(&ares_cwd), &["out/", "out/result.json"][..]);
    let report: Value =
        serde_json::from_slice(&fs::read(ares_cwd.join("out/result.json")).unwrap()).unwrap();
    assert_eq!(report["return_code"], -100);
    assert_eq!(report["plate_index"], 1);
}
