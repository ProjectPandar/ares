use std::fs;
use std::path::Path;

use super::saved_multi_object::sorted_object_block;
use super::{archive_members, compare_archive_members};
use crate::{OrcaRunner, runner::repo_root};

#[test]
fn unsliced_saved_single_object_export_orient_matches_native_d15() {
    check("tests/adaptive/d15.3mf");
}

#[test]
fn unsliced_saved_single_object_export_orient_matches_native_d30() {
    check("tests/adaptive/d30.3mf");
}

#[test]
fn unsliced_saved_single_object_export_orient_matches_native_resource_control() {
    check("tests/parity/3mf-resource-build/control.3mf");
}

#[test]
fn unsliced_saved_single_object_export_orient_matches_native_resource_positive() {
    check("tests/parity/3mf-resource-build/positive.3mf");
}

#[test]
fn unsliced_saved_single_object_export_orient_matches_native_item_ignore_control() {
    check("tests/parity/3mf-resource-item-ignore/control.3mf");
}

#[test]
fn unsliced_saved_single_object_export_orient_matches_native_item_ignore_positive() {
    check("tests/parity/3mf-resource-item-ignore/positive.3mf");
}

#[test]
fn unsliced_saved_multi_object_export_orient_matches_native_crossing_gaps() {
    check("tests/parity/mesh-edge-pairing/crossing-gaps.3mf");
}

#[test]
fn unsliced_saved_multi_object_export_orient_matches_native_two_objects_absent() {
    check("tests/parity/object-layer-profiles/two-objects-absent.3mf");
}

#[test]
fn unsliced_saved_multi_object_export_orient_matches_native_explicit_shared() {
    check("tests/parity/shared-mesh-centering/explicit-shared.3mf");
}

#[test]
fn unsliced_saved_multi_object_export_orient_matches_native_belt_by_object() {
    check("tests/parity/belt-placement/by-object.3mf");
}

#[test]
fn unsliced_saved_multi_object_export_orient_matches_native_belt_distinct() {
    check("tests/parity/belt-placement/distinct.3mf");
}

#[test]
fn unsliced_saved_multi_object_export_orient_matches_native_crosshatch_control() {
    check("tests/parity/crosshatch-ordering/control.3mf");
}

#[test]
fn unsliced_saved_single_object_export_without_orient_matches_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = runner.work_dir().join("orient-plain-control");
    run_compare(&runner, &root, "tests/adaptive/d15.3mf", &[]);
}

fn check(path: &str) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let tag = Path::new(path)
        .file_stem()
        .unwrap()
        .to_str()
        .unwrap()
        .to_owned();
    let root = runner.work_dir().join(format!("orient-{tag}"));
    run_compare(&runner, &root, path, &["--orient", "1"]);
}

fn run_compare(runner: &OrcaRunner, root: &Path, path: &str, orient: &[&str]) {
    let source = repo_root().join(path);
    let export = |bin: &Path, label: &str| {
        let cwd = root.join(label);
        fs::create_dir_all(&cwd).unwrap();
        let name = source.file_name().unwrap().to_str().unwrap().to_owned();
        fs::copy(&source, cwd.join(&name)).unwrap();
        let mut args: Vec<String> = orient.iter().map(|flag| flag.to_string()).collect();
        args.extend(["--export-3mf".into(), "export.3mf".into(), name]);
        let result = std::process::Command::new(bin)
            .current_dir(&cwd)
            .env_remove("DISPLAY")
            .env_remove("WAYLAND_DISPLAY")
            .args(&args)
            .output()
            .unwrap();
        assert!(
            result.status.success(),
            "{bin:?} failed for {path} in {cwd:?}: {}",
            String::from_utf8_lossy(&result.stderr)
        );
        archive_members(&cwd.join("export.3mf"))
    };
    let native = sorted_object_block(export(runner.bin(), "native"));
    let ares = sorted_object_block(export(Path::new(env!("CARGO_BIN_EXE_ares")), "ares"));
    compare_archive_members(&native, &ares, &root.join("ares/export.3mf"));
}
