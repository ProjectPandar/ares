//! G-code emission v2.5.5 parity witnesses.

use std::{
    fs,
    path::{Path, PathBuf},
    process::Command,
};

use crate::runner::OrcaRunner;

fn fixture(rel: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../tests/parity")
        .join(rel)
}

fn slice(binary: &Path, root: &Path, fixture_rel: &str, label: &str) -> String {
    let dir = root.join(label);
    fs::create_dir_all(dir.join("in")).unwrap();
    fs::copy(fixture(fixture_rel), dir.join("in/p.3mf")).unwrap();
    fs::create_dir_all(dir.join("out")).unwrap();
    let output = Command::new(binary)
        .current_dir(&dir)
        .env("LC_ALL", "C")
        .env_remove("DISPLAY")
        .env_remove("WAYLAND_DISPLAY")
        .args(["--outputdir", "out", "--slice", "0", "in/p.3mf"])
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{label}: {:?} failed: {}",
        binary,
        String::from_utf8_lossy(&output.stderr)
    );
    let mut gcode = None;
    for entry in fs::read_dir(dir.join("out")).unwrap() {
        let path = entry.unwrap().path();
        if path.extension().is_some_and(|ext| ext == "gcode") {
            gcode = Some(fs::read_to_string(path).unwrap());
        }
    }
    gcode.expect("sliced gcode")
}

fn config_block(gcode: &str) -> &str {
    let start = gcode.find("; CONFIG_BLOCK_START\n").unwrap();
    let end = gcode[start..].find("; CONFIG_BLOCK_END").unwrap() + start;
    &gcode[start..end]
}

fn compare_config_block(runner: &OrcaRunner, fixture_rel: &str, label: &str) -> String {
    let root = tempfile::tempdir().unwrap();
    let native = slice(
        runner.bin(),
        root.path(),
        fixture_rel,
        &format!("{label}-native"),
    );
    let ares = slice(
        Path::new(env!("CARGO_BIN_EXE_ares")),
        root.path(),
        fixture_rel,
        &format!("{label}-ares"),
    );
    assert_eq!(
        config_block(&ares),
        config_block(&native),
        "{label}: config block"
    );
    native
}

#[test]
fn non_bbl_config_block_omits_bed_temperature_formula() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let native = compare_config_block(
        &runner,
        "belt-tree-support/hybrid-cantilever.3mf",
        "non-bbl-formula",
    );
    assert!(!native.contains("; bed_temperature_formula = "));
}

#[test]
fn bbl_config_block_keeps_bed_temperature_formula() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let native = compare_config_block(
        &runner,
        "validation/bbl-toolchange-boundary.3mf",
        "bbl-formula",
    );
    assert!(native.contains("; bed_temperature_formula = "));
}
