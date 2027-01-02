use std::{fs, path::Path};

use serde_json::Value;

use super::{invoke, write_saved_input};
use crate::{
    native_wall_clock::result_comparison_bytes,
    runner::{OrcaRunner, repo_root},
};

const ARCHIVE: &str = "exported.3mf";
const STDOUT: &[u8] = b"run found error, return -2, exit...\n";

struct Case<'a> {
    selection: &'a str,
    total: usize,
    two_plates: bool,
    flags: &'a [&'a str],
    logfile: Option<&'a str>,
}

#[test]
fn one_plate_above_count_matches_native() {
    compare(Case {
        selection: "2",
        total: 1,
        two_plates: false,
        flags: &[],
        logfile: Some("00000.log"),
    });
}

#[test]
fn two_plate_above_count_matches_native() {
    compare(Case {
        selection: "3",
        total: 2,
        two_plates: true,
        flags: &[],
        logfile: Some("00000.log"),
    });
}

#[test]
fn negative_saved_selection_matches_native() {
    compare(Case {
        selection: "-1",
        total: 1,
        two_plates: false,
        flags: &[],
        logfile: Some("00000.log"),
    });
}

#[test]
fn negative_two_plate_selection_matches_native() {
    compare(Case {
        selection: "-1",
        total: 2,
        two_plates: true,
        flags: &[],
        logfile: Some("00000.log"),
    });
}

#[test]
fn debug_zero_suppresses_saved_invalid_plate_log() {
    compare(Case {
        selection: "2",
        total: 1,
        two_plates: false,
        flags: &["--debug", "0"],
        logfile: None,
    });
}

#[test]
fn saved_invalid_plate_log_uses_requested_logfile() {
    compare(Case {
        selection: "2",
        total: 1,
        two_plates: false,
        flags: &["--debug", "1", "--logfile", "diag.log"],
        logfile: Some("diag.log"),
    });
}

fn compare(case: Case<'_>) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = runner.work_dir();
    let source = root.join("source/cwd");
    fs::create_dir_all(&source).unwrap();
    let input = if case.two_plates {
        fs::copy(
            repo_root().join("tests/parity/custom-gcode-overview/two-plates.3mf"),
            source.join("source.3mf"),
        )
        .unwrap();
        assert_eq!(
            invoke(
                runner.bin(),
                &source,
                &["--arrange", "0", "--export-3mf", "saved.3mf", "source.3mf"],
            ),
            Some(0),
            "Native resave in {source:?}"
        );
        fs::read(source.join("saved.3mf")).unwrap()
    } else {
        write_saved_input(&runner, &source);
        fs::read(source.join("saved.3mf")).unwrap()
    };
    let mut argv = vec!["--slice", case.selection, "--export-3mf", ARCHIVE];
    argv.extend_from_slice(case.flags);
    argv.push("saved.3mf");
    let native = root.join("native");
    let ares = root.join("ares");
    for (run, bin) in [
        (&native, runner.bin().as_path()),
        (&ares, Path::new(env!("CARGO_BIN_EXE_ares"))),
    ] {
        let cwd = run.join("cwd");
        fs::create_dir_all(&cwd).unwrap();
        fs::write(cwd.join("saved.3mf"), &input).unwrap();
        assert_eq!(invoke(bin, &cwd, &argv), Some(254), "{run:?}");
        assert_eq!(fs::read(cwd.join("saved.3mf")).unwrap(), input, "{run:?}");
    }
    for channel in ["stdout.log", "stderr.log"] {
        assert_eq!(
            fs::read(native.join(channel)).unwrap(),
            fs::read(ares.join(channel)).unwrap(),
            "{channel}: {root:?}"
        );
    }
    assert_eq!(
        fs::read(native.join("stdout.log")).unwrap(),
        STDOUT,
        "{root:?}"
    );
    assert!(
        fs::read(native.join("stderr.log")).unwrap().is_empty(),
        "{root:?}"
    );
    let native_cwd = native.join("cwd");
    let ares_cwd = ares.join("cwd");
    let invalid_line = format!(
        "invalid plate id {}, total {}\n",
        case.selection, case.total
    );
    match case.logfile {
        Some(path) => {
            let native_log = fs::read(native_cwd.join(path)).unwrap();
            assert!(
                native_log.ends_with(invalid_line.as_bytes()),
                "Native log in {root:?}: {:?}",
                String::from_utf8_lossy(&native_log)
            );
            assert_eq!(
                fs::read(ares_cwd.join(path)).unwrap(),
                native_log,
                "log bytes at {path}: {root:?}"
            );
            if path != "00000.log" {
                assert!(!native_cwd.join("00000.log").exists(), "{root:?}");
                assert!(!ares_cwd.join("00000.log").exists(), "{root:?}");
            }
        }
        None => {
            assert!(!native_cwd.join("00000.log").exists(), "{root:?}");
            assert!(!ares_cwd.join("00000.log").exists(), "{root:?}");
        }
    }
    let native_report = fs::read(native_cwd.join("result.json")).unwrap();
    let report: Value = serde_json::from_slice(&native_report).unwrap();
    assert_eq!(report["return_code"], -2, "{root:?}");
    assert_eq!(report["plate_index"], 0, "{root:?}");
    assert_eq!(
        report["error_string"], "Invalid parameters to the slicer.",
        "{root:?}"
    );
    assert!(report.get("sliced_plates").is_none(), "{root:?}");
    assert_eq!(
        result_comparison_bytes(&fs::read(ares_cwd.join("result.json")).unwrap()),
        result_comparison_bytes(&native_report),
        "whole result report: {root:?}"
    );
    let inventory = |side: &Path| {
        let text = fs::read_to_string(side.join("inventory.txt")).unwrap();
        assert!(!text.contains(ARCHIVE), "archive in {side:?}: {text}");
        assert!(!text.contains(".gcode"), "G-code in {side:?}: {text}");
        assert!(
            text.lines()
                .filter(|line| !line.starts_with("cwd/"))
                .all(|line| line.ends_with('/')),
            "temporary file in {side:?}: {text}"
        );
        let mut paths: Vec<String> = text
            .lines()
            .filter_map(|line| line.strip_prefix("cwd/"))
            .map(|line| line.split('\t').next().unwrap().to_owned())
            .collect();
        paths.sort_unstable();
        paths
    };
    assert_eq!(
        inventory(&native),
        inventory(&ares),
        "output inventory: {root:?}"
    );
}
