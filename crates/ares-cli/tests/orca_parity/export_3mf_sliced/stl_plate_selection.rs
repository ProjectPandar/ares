use std::{
    fs,
    path::{Path, PathBuf},
};

use serde_json::{Value, json};

use super::super::direct_stl_slice::{inventory, normalized_report};
use super::{OrcaRunner, SETTINGS, STL, invoke, read_members};
use crate::native_wall_clock::result_comparison_bytes;

const ARCHIVE: &str = "export.3mf";
const INVALID_STDOUT: &[u8] = b"run found error, return -2, exit...\n";
const INVALID_LINE: &[u8] = b"invalid plate id -1, total 1\n";

#[derive(Clone, Copy)]
enum LogExpectation {
    Default,
    Disabled,
    File,
}

#[test]
fn positive_slice_before_export_matches_native() {
    positive(&["--slice", "2", "--export-3mf", ARCHIVE], false, 2);
}

#[test]
fn positive_slice_after_export_matches_native() {
    positive(&["--export-3mf", ARCHIVE, "--slice", "2"], false, 2);
}

#[test]
fn positive_slice_with_outputdir_matches_native() {
    positive(
        &[
            "--slice",
            "2",
            "--outputdir",
            "out",
            "--export-3mf",
            ARCHIVE,
        ],
        true,
        2,
    );
}

#[test]
fn higher_positive_slice_selector_matches_native() {
    positive(&["--slice", "3", "--export-3mf", ARCHIVE], false, 3);
}

#[test]
fn negative_slice_export_matches_native() {
    negative(
        &["--slice", "-1", "--export-3mf", ARCHIVE],
        false,
        LogExpectation::Default,
    );
}

#[test]
fn negative_slice_with_outputdir_matches_native() {
    negative(
        &[
            "--slice",
            "-1",
            "--outputdir",
            "out",
            "--export-3mf",
            ARCHIVE,
        ],
        true,
        LogExpectation::Default,
    );
}

#[test]
fn negative_slice_debug_zero_suppresses_export_log() {
    negative(
        &["--slice", "-1", "--debug", "0", "--export-3mf", ARCHIVE],
        false,
        LogExpectation::Disabled,
    );
}

#[test]
fn negative_slice_logfile_redirects_export_log() {
    negative(
        &[
            "--slice",
            "-1",
            "--logfile",
            "diag.log",
            "--export-3mf",
            ARCHIVE,
        ],
        false,
        LogExpectation::File,
    );
}

fn prepare(runner: &OrcaRunner, outputdir: bool) -> (PathBuf, PathBuf, PathBuf) {
    let root = runner.work_dir().to_path_buf();
    let native = root.join("native/cwd");
    let ares = root.join("ares/cwd");
    for dir in [&native, &ares] {
        fs::create_dir_all(dir).unwrap();
        if outputdir {
            fs::create_dir(dir.join("out")).unwrap();
        }
    }
    super::write_inputs(&native);
    for name in [STL, "machine.json", "process.json", "filament.json"] {
        fs::copy(native.join(name), ares.join(name)).unwrap();
    }
    (root, native, ares)
}

fn product_dir(dir: &Path, outputdir: bool) -> PathBuf {
    if outputdir {
        dir.join("out")
    } else {
        dir.to_path_buf()
    }
}

fn positive(actions: &[&str], outputdir: bool, selector: u64) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let (root, native, ares) = prepare(&runner, outputdir);
    let mut argv = [SETTINGS.as_slice(), actions].concat();
    argv.push(STL);
    assert_eq!(
        invoke(runner.bin(), &native, &argv),
        Some(0),
        "Native at {}",
        root.display()
    );
    let ares_exit = invoke(Path::new(env!("CARGO_BIN_EXE_ares")), &ares, &argv);
    assert_eq!(
        ares_exit,
        Some(0),
        "Ares at {}: {}",
        root.display(),
        String::from_utf8_lossy(&fs::read(ares.parent().unwrap().join("stderr.log")).unwrap())
    );
    for side in [&native, &ares] {
        for stream in ["stdout.log", "stderr.log"] {
            let bytes = fs::read(side.parent().unwrap().join(stream)).unwrap();
            assert!(
                bytes.is_empty(),
                "{} {stream} at {}",
                side.display(),
                root.display()
            );
        }
    }
    let native_out = product_dir(&native, outputdir);
    let ares_out = product_dir(&ares, outputdir);
    let products = |dir: &Path| {
        inventory(dir)
            .into_iter()
            .filter(|name| name != "00000.log")
            .collect::<Vec<_>>()
    };
    let mut inputs = vec![
        STL.to_owned(),
        "machine.json".to_owned(),
        "process.json".to_owned(),
        "filament.json".to_owned(),
    ];
    if outputdir {
        inputs.push("out".to_owned());
        let expected_out = vec![ARCHIVE.to_owned(), "result.json".to_owned()];
        assert_eq!(
            inventory(&native_out),
            expected_out,
            "Native out at {}",
            root.display()
        );
        assert_eq!(
            inventory(&ares_out),
            expected_out,
            "Ares out at {}",
            root.display()
        );
        for side in [&native, &ares] {
            assert!(!side.join(ARCHIVE).exists());
            assert!(!side.join("result.json").exists());
            assert!(!side.join("plate_1.gcode").exists());
            assert!(!side.join("out").join("plate_1.gcode").exists());
        }
    } else {
        inputs.extend([ARCHIVE.to_owned(), "result.json".to_owned()]);
    }
    inputs.sort_unstable();
    assert_eq!(
        products(&native),
        inputs,
        "Native cwd at {}",
        root.display()
    );
    assert_eq!(products(&ares), inputs, "Ares cwd at {}", root.display());
    let native_report = normalized_report(&native_out);
    assert_eq!(native_report["return_code"], json!(0), "{}", root.display());
    assert_eq!(
        native_report["plate_index"],
        json!(selector),
        "{}",
        root.display()
    );
    assert_eq!(
        native_report["error_string"],
        "Success.",
        "{}",
        root.display()
    );
    assert!(
        native_report.get("sliced_plates").is_none(),
        "{}",
        root.display()
    );
    assert_eq!(
        native_report["layer_height"],
        json!(0.0),
        "{}",
        root.display()
    );
    assert_eq!(native_report["wall_loops"], json!(0), "{}", root.display());
    assert_eq!(
        native_report["sparse_infill_density"],
        json!(0.0),
        "{}",
        root.display()
    );
    assert_eq!(
        normalized_report(&ares_out),
        native_report,
        "report differs at {}",
        root.display()
    );
    let native_members = read_members(&native_out.join(ARCHIVE));
    let ares_members = read_members(&ares_out.join(ARCHIVE));
    assert_eq!(
        native_members.len(),
        ares_members.len(),
        "{}",
        root.display()
    );
    for (native_member, ares_member) in native_members.iter().zip(&ares_members) {
        assert_eq!(native_member.name, ares_member.name, "{}", root.display());
        assert_eq!(
            native_member.bytes,
            ares_member.bytes,
            "{} differs at {}",
            native_member.name,
            root.display()
        );
    }
    for member in &native_members {
        assert!(
            !member.name.ends_with(".gcode")
                && !member.name.ends_with(".gcode.md5")
                && member.name != "Metadata/plate_1.json",
            "unexpected sliced member {} at {}",
            member.name,
            root.display()
        );
    }
}

fn negative(actions: &[&str], outputdir: bool, log: LogExpectation) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let (root, native, ares) = prepare(&runner, outputdir);
    let mut argv = [SETTINGS.as_slice(), actions].concat();
    argv.push(STL);
    assert_eq!(
        invoke(runner.bin(), &native, &argv),
        Some(254),
        "Native at {}",
        root.display()
    );
    assert_eq!(
        invoke(Path::new(env!("CARGO_BIN_EXE_ares")), &ares, &argv),
        Some(254),
        "Ares at {}",
        root.display()
    );
    for side in [&native, &ares] {
        let parent = side.parent().unwrap();
        assert_eq!(
            fs::read(parent.join("stdout.log")).unwrap(),
            INVALID_STDOUT,
            "{} stdout at {}",
            side.display(),
            root.display()
        );
        assert!(
            fs::read(parent.join("stderr.log")).unwrap().is_empty(),
            "{}",
            root.display()
        );
    }
    let log_name = match log {
        LogExpectation::Default => Some("00000.log"),
        LogExpectation::File => Some("diag.log"),
        LogExpectation::Disabled => None,
    };
    for side in [&native, &ares] {
        if let Some(name) = log_name {
            assert_eq!(
                fs::read(side.join(name)).unwrap(),
                INVALID_LINE,
                "{} {name} at {}",
                side.display(),
                root.display()
            );
        }
        if !matches!(log, LogExpectation::Default) {
            assert!(!side.join("00000.log").exists(), "{}", root.display());
        }
        if log_name != Some("diag.log") {
            assert!(!side.join("diag.log").exists(), "{}", root.display());
        }
    }
    let native_out = product_dir(&native, outputdir);
    let ares_out = product_dir(&ares, outputdir);
    let native_result = fs::read(native_out.join("result.json")).unwrap();
    let ares_result = fs::read(ares_out.join("result.json")).unwrap();
    let report: Value = serde_json::from_slice(&native_result).unwrap();
    assert_eq!(report["return_code"], json!(-2), "{}", root.display());
    assert_eq!(report["plate_index"], json!(0), "{}", root.display());
    assert_eq!(
        report["error_string"],
        json!("Invalid parameters to the slicer."),
        "{}",
        root.display()
    );
    assert!(report.get("sliced_plates").is_none(), "{}", root.display());
    assert_eq!(
        result_comparison_bytes(&ares_result),
        result_comparison_bytes(&native_result),
        "report differs at {}",
        root.display()
    );
    let products = |dir: &Path| {
        inventory(dir)
            .into_iter()
            .filter(|name| !matches!(name.as_str(), "00000.log" | "diag.log"))
            .collect::<Vec<_>>()
    };
    for side in [&native, &ares] {
        for path in [
            ARCHIVE,
            "plate_1.gcode",
            "out/export.3mf",
            "out/plate_1.gcode",
        ] {
            assert!(!side.join(path).exists(), "{path} at {}", root.display());
        }
    }
    let mut inputs = vec![
        STL.to_owned(),
        "machine.json".to_owned(),
        "process.json".to_owned(),
        "filament.json".to_owned(),
    ];
    if outputdir {
        inputs.push("out".to_owned());
        assert_eq!(
            inventory(&native_out),
            vec!["result.json".to_owned()],
            "{}",
            root.display()
        );
        assert_eq!(
            inventory(&ares_out),
            vec!["result.json".to_owned()],
            "{}",
            root.display()
        );
    } else {
        inputs.push("result.json".to_owned());
    }
    inputs.sort_unstable();
    assert_eq!(
        products(&native),
        inputs,
        "Native cwd at {}",
        root.display()
    );
    assert_eq!(products(&ares), inputs, "Ares cwd at {}", root.display());
}
