use std::fs;
use std::path::Path;

use super::{archive_members, compare_archive_members};
use crate::{
    OrcaRunner,
    runner::{repo_root, stages},
};

#[test]
fn saved_instance_below_the_bed_minimum_stays_unassigned() {
    check_offset_bed(false);
}

#[test]
fn repaired_instance_below_the_bed_minimum_stays_unassigned() {
    check_offset_bed(true);
}

fn check_offset_bed(repair: bool) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = runner.work_dir();
    let profiles = repo_root().join("OrcaSlicer/resources/profiles/Snapmaker");
    let machine = profiles.join("machine/Snapmaker U1 (0.4 nozzle).json");
    let process = profiles.join("process/0.20 Standard @Snapmaker U1 (0.4 nozzle).json");
    let filament = profiles.join("filament/Generic PETG @U1 0.4 nozzle.json");
    let cube = repo_root().join("tests/parity/inspect-paint-tiny/tiny-cube.stl");
    // Native cannot arrange this tiny hull, so it stays at (0, 0) outside the U1 bed.
    stages::run_live(
        runner.bin(),
        [
            "--load-settings".to_owned(),
            format!("{};{}", machine.display(), process.display()),
            "--load-filaments".to_owned(),
            filament.to_str().unwrap().to_owned(),
            "--arrange".to_owned(),
            "1".to_owned(),
            "--nozzle-volume-type".to_owned(),
            "Standard,Standard,Standard,Standard".to_owned(),
            "--export-3mf".to_owned(),
            "saved.3mf".to_owned(),
            cube.to_str().unwrap().to_owned(),
        ],
        stages::Stage::Export,
        root,
    )
    .unwrap();
    let saved = fs::read(root.join("saved.3mf")).unwrap();
    assert_export_matches_native(&runner, root, &saved, repair);
}

#[test]
fn unsliced_export_reassigns_absent_selected_plate_instance_geometrically() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = runner.work_dir().join("selected-plate-absent");
    let input = repo_root().join("tests/parity/object-layer-profiles/selected-plate-absent.3mf");
    assert_export_matches_native(&runner, &root, &fs::read(input).unwrap(), false);
}

fn assert_export_matches_native(runner: &OrcaRunner, root: &Path, source: &[u8], repair: bool) {
    let native = export(root, "native", runner.bin(), source, repair);
    let ares = export(
        root,
        "ares",
        Path::new(env!("CARGO_BIN_EXE_ares")),
        source,
        repair,
    );
    // Split-member order is not stable upstream (the exporter's
    // object map iterates in allocation order), so compare payloads
    // by member name; membership itself is in the plate records.
    let mut native = native;
    let mut ares = ares;
    native.sort_by(|left, right| left.0.cmp(&right.0));
    ares.sort_by(|left, right| left.0.cmp(&right.0));
    compare_archive_members(&native, &ares, &root.join("ares/export.3mf"));
}

fn export(
    root: &Path,
    label: &str,
    bin: &Path,
    input: &[u8],
    repair: bool,
) -> Vec<(String, Vec<u8>)> {
    let cwd = root.join(label);
    fs::create_dir_all(&cwd).unwrap();
    fs::write(cwd.join("input.3mf"), input).unwrap();
    let result = std::process::Command::new(bin)
        .current_dir(&cwd)
        .env_remove("DISPLAY")
        .env_remove("WAYLAND_DISPLAY")
        .args(repair.then_some("--repair"))
        .args(["--arrange", "0", "--export-3mf", "export.3mf", "input.3mf"])
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "{bin:?} failed in {cwd:?}: {}",
        String::from_utf8_lossy(&result.stderr)
    );
    archive_members(&cwd.join("export.3mf"))
}
