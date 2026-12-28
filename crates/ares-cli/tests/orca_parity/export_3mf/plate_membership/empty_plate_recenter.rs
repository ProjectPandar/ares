//! CLI recentering of saved 3MFs whose `<plate>` lists no `<model_instance>`
//! entries while `3D/3dmodel.model` contains build items
//! (`PartPlate.cpp:4741-4783,7490-7537,8690`, `OrcaSlicer.cpp:4540-4714`).

use std::fs;
use std::path::Path;
use std::process::Command;

use super::super::{archive_members, compare_archive_members};
use crate::{OrcaRunner, runner::repo_root};

fn export_with_args(
    root: &Path,
    label: &str,
    bin: &Path,
    args: &[String],
    fixture: &Path,
) -> Vec<(String, Vec<u8>)> {
    let cwd = root.join(label);
    fs::create_dir_all(&cwd).unwrap();
    let result = crate::runner::native_command::output(
        Command::new(bin)
            .current_dir(&cwd)
            .env_remove("DISPLAY")
            .env_remove("WAYLAND_DISPLAY")
            .arg("--debug")
            .arg("0")
            .args(args)
            .arg("--export-3mf")
            .arg("export.3mf")
            .arg(fixture),
    );
    assert!(
        result.status.success(),
        "{bin:?} failed in {cwd:?}: {}",
        String::from_utf8_lossy(&result.stderr)
    );
    let mut members = archive_members(&cwd.join("export.3mf"));
    members.sort_by(|left, right| left.0.cmp(&right.0));
    members
}

fn assert_case_matches_native(
    runner: &OrcaRunner,
    subdir: &str,
    args: &[String],
    fixture_rel: &str,
) {
    let root = runner.work_dir().join(subdir);
    let fixture = repo_root().join(fixture_rel);
    let native = export_with_args(&root, "native", runner.bin(), args, &fixture);
    let ares = export_with_args(
        &root,
        "ares",
        Path::new(env!("CARGO_BIN_EXE_ares")),
        args,
        &fixture,
    );
    compare_archive_members(&native, &ares, &root.join("ares/export.3mf"));
}

#[test]
fn empty_plate_shrunk_bed_recenters_build_items_and_tower_like_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let profiles = repo_root().join("OrcaSlicer/resources/profiles/BBL");
    let machine = profiles.join("machine/Bambu Lab X1 Carbon 0.4 nozzle.json");
    let process = profiles.join("process/0.20mm Standard @BBL X1C.json");
    let args = vec![
        "--load-settings".to_owned(),
        format!("{};{}", machine.display(), process.display()),
    ];
    for (label, fixture) in [
        (
            "x1-04-outer-only",
            "tests/parity/validation/kobra3-centered/0.4-outer-only.3mf",
        ),
        (
            "x1-kobra3-file-start",
            "tests/parity/no-move-z-lift/kobra3-file-start-writeback.3mf",
        ),
        (
            "x1-kobra3-by-object",
            "tests/parity/no-move-z-lift/kobra3-by-object-stock-hop.3mf",
        ),
    ] {
        assert_case_matches_native(&runner, label, &args, fixture);
    }
}

#[test]
fn empty_plate_equal_bed_exclusion_recenters_build_items_and_tower_like_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let args = vec![
        "--bed-exclude-area".to_owned(),
        "0x0,20x0,20x20,0x20".to_owned(),
    ];
    assert_case_matches_native(
        &runner,
        "equal-bed-exclusion",
        &args,
        "tests/parity/validation/kobra3-centered/0.4-outer-only.3mf",
    );
}
