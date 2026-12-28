use std::fs;
use std::path::Path;

use super::{archive_members, compare_archive_members};
use crate::{OrcaRunner, runner::repo_root};

#[test]
fn unsliced_stl_export_orient_default_arrange_matches_native_hole() {
    check("tests/parity/arachne/hole.stl");
}

#[test]
fn unsliced_stl_export_orient_default_arrange_matches_native_neck() {
    check("tests/parity/arachne/neck.stl");
}

#[test]
fn unsliced_stl_export_orient_default_arrange_matches_native_short_branch() {
    check("tests/parity/arachne/short-branch.stl");
}

#[test]
fn unsliced_stl_export_orient_default_arrange_matches_native_wide() {
    check("tests/parity/arachne/wide.stl");
}

#[test]
fn unsliced_stl_export_orient_default_arrange_matches_native_tetrahedron() {
    check("tests/parity/irregular-tetrahedron.stl");
}

#[test]
fn unsliced_stl_export_orient_default_arrange_matches_native_wedge() {
    check("tests/parity/non-symmetric-wedge.stl");
}

#[test]
fn unsliced_stl_export_without_orient_matches_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = runner.work_dir().join("stl-orient-plain-control");
    run_compare(&runner, &root, "tests/parity/arachne/hole.stl", &[]);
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
    let root = runner.work_dir().join(format!("stl-orient-{tag}"));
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
        let result = crate::runner::native_command::output(
            std::process::Command::new(bin)
                .current_dir(&cwd)
                .env_remove("DISPLAY")
                .env_remove("WAYLAND_DISPLAY")
                .args(&args),
        );
        assert!(
            result.status.success(),
            "{bin:?} failed for {path} in {cwd:?}: {}",
            String::from_utf8_lossy(&result.stderr)
        );
        archive_members(&cwd.join("export.3mf"))
    };
    let native = export(runner.bin(), "native");
    let ares = export(Path::new(env!("CARGO_BIN_EXE_ares")), "ares");
    compare_archive_members(&native, &ares, &root.join("ares/export.3mf"));
}
