use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

fn fixture() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join("tests/parity/adaptive-cubic-bodies/k1-stock.3mf")
}

fn run_engine(executable: &str, outputdir: &str, root: &Path) -> Output {
    let appdir = root.join("appdir");
    let tmpdir = root.join("tmp");
    fs::create_dir_all(&appdir).expect("create appdir");
    fs::create_dir_all(&tmpdir).expect("create tmpdir");
    fs::copy(fixture(), root.join("input.3mf")).expect("copy fixture");
    Command::new(executable)
        .current_dir(root)
        .env("ORCA_JOB_APPDIR", appdir)
        .env("TMPDIR", tmpdir)
        .args(["--slice", "1", "--outputdir", outputdir, "input.3mf"])
        .output()
        .expect("run CLI")
}

#[test]
fn selected_project_creates_absent_single_output_directory() {
    let native_root = tempfile::tempdir().expect("native tempdir");
    let ares_root = tempfile::tempdir().expect("ares tempdir");
    let native = run_engine(
        &std::env::var("ARES_ORCA_BIN").expect("ARES_ORCA_BIN"),
        "out",
        native_root.path(),
    );
    let ares = run_engine(env!("CARGO_BIN_EXE_ares"), "out", ares_root.path());

    assert!(native.status.success(), "Native failed: {native:?}");
    assert!(ares.status.success(), "Ares failed: {ares:?}");
    assert!(native_root.path().join("out/plate_1.gcode").is_file());
    assert!(ares_root.path().join("out/plate_1.gcode").is_file());
}

#[test]
fn selected_project_rejects_missing_output_grandparent() {
    let native_root = tempfile::tempdir().expect("native tempdir");
    let ares_root = tempfile::tempdir().expect("ares tempdir");
    let native = run_engine(
        &std::env::var("ARES_ORCA_BIN").expect("ARES_ORCA_BIN"),
        "missing/inner",
        native_root.path(),
    );
    let ares = run_engine(
        env!("CARGO_BIN_EXE_ares"),
        "missing/inner",
        ares_root.path(),
    );

    assert!(
        !native.status.success(),
        "Native unexpectedly succeeded: {native:?}"
    );
    assert!(
        !ares.status.success(),
        "Ares unexpectedly succeeded: {ares:?}"
    );
    assert_ne!(native.status.code(), ares.status.code());
    for root in [native_root.path(), ares_root.path()] {
        assert!(!root.join("missing").exists());
        assert!(!root.join("missing/inner/plate_1.gcode").exists());
    }
}
