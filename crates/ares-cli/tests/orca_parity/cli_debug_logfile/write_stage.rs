use std::{fs, path::Path};

use super::saved_template::artifact_dir;
use crate::{
    case_support::{cli_no_check::inventory, invoke_cli},
    native_wall_clock::result_comparison_bytes,
    runner::{OrcaRunner, repo_root},
};

const SOURCE: &str = "adaptive-cubic-bodies/mk4-stock.3mf";
const CATCH: &[u8] = b"found slicing or export error for partplate 1\n";
const BLOCKED_TEMPORARY: &[u8] = b"G-code export to out/plate_1.gcode failed.\nCannot open the file for writing.\n\nfound slicing or export error for partplate 1\n";

enum Obstacle {
    BlockedTemporary,
    MissingGrandparent,
    TargetDirectory,
}

#[test]
fn blocked_temporary_records_catch_line_once() {
    compare(Obstacle::BlockedTemporary, BLOCKED_TEMPORARY);
}

#[test]
fn missing_grandparent_records_catch_line_once() {
    compare(Obstacle::MissingGrandparent, CATCH);
}

#[test]
fn target_directory_records_catch_line_once() {
    compare(Obstacle::TargetDirectory, CATCH);
}

fn compare(obstacle: Obstacle, expected_log: &[u8]) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = artifact_dir("write-stage-log-");
    let source_cwd = root.join("source/cwd");
    fs::create_dir_all(&source_cwd).unwrap();
    let fixture = repo_root().join("tests/parity").join(SOURCE);
    assert_eq!(
        invoke_cli(
            runner.bin(),
            &source_cwd,
            &["--export-3mf", "saved.3mf", fixture.to_str().unwrap()]
        ),
        Some(0),
        "{root:?}"
    );
    let saved = fs::read(source_cwd.join("saved.3mf")).unwrap();
    let (outputdir, precreate) = match obstacle {
        Obstacle::BlockedTemporary => ("out", Some("out/plate_1.gcode.tmp")),
        Obstacle::MissingGrandparent => ("missing/out", None),
        Obstacle::TargetDirectory => ("out", Some("out/plate_1.gcode")),
    };
    let argv = ["--slice", "1", "--outputdir", outputdir, "saved.3mf"];
    for (engine, bin) in [
        ("native", runner.bin().as_path()),
        ("ares", Path::new(env!("CARGO_BIN_EXE_ares"))),
    ] {
        let cwd = root.join(engine).join("cwd");
        fs::create_dir_all(&cwd).unwrap();
        if let Some(path) = precreate {
            fs::create_dir_all(cwd.join(path)).unwrap();
        }
        fs::write(cwd.join("saved.3mf"), &saved).unwrap();
        assert_eq!(
            invoke_cli(bin, &cwd, &argv),
            Some(156),
            "{engine}: {root:?}"
        );
    }

    let native_cwd = root.join("native/cwd");
    let ares_cwd = root.join("ares/cwd");
    for name in ["stdout.log", "stderr.log"] {
        assert_eq!(
            fs::read(root.join("native").join(name)).unwrap(),
            fs::read(root.join("ares").join(name)).unwrap(),
            "{name}: {root:?}"
        );
    }
    let native_log = fs::read(native_cwd.join("00000.log")).unwrap();
    assert_eq!(native_log, expected_log, "Native log: {root:?}");
    assert_eq!(
        fs::read(ares_cwd.join("00000.log")).unwrap(),
        expected_log,
        "Ares log: {root:?}"
    );
    assert_eq!(inventory(&ares_cwd), inventory(&native_cwd), "{root:?}");
    if matches!(obstacle, Obstacle::MissingGrandparent) {
        for cwd in [&native_cwd, &ares_cwd] {
            assert!(!cwd.join("missing").exists(), "{root:?}");
            assert!(!cwd.join("result.json").exists(), "{root:?}");
        }
    } else {
        let native_result = fs::read(native_cwd.join("out/result.json")).unwrap();
        let ares_result = fs::read(ares_cwd.join("out/result.json")).unwrap();
        assert_eq!(
            result_comparison_bytes(&ares_result),
            result_comparison_bytes(&native_result),
            "{root:?}"
        );
        for cwd in [&native_cwd, &ares_cwd] {
            assert!(!cwd.join("out/plate_1.gcode").is_file(), "{root:?}");
        }
    }
}
