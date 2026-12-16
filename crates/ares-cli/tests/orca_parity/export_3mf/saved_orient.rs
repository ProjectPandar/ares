use std::fs;
use std::path::Path;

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

/// Multi-plate inputs are resaved by Native first so the loaded settings use
/// the Native-saved form, then compared under `--orient 1` in both lanes.
#[test]
fn unsliced_saved_multi_plate_export_orient_matches_native_rotated_two_cubes() {
    check_resaved("tests/parity/aligned-seam-rotated-object/rotated-two-cubes.3mf");
}

#[test]
fn unsliced_saved_multi_plate_export_orient_matches_native_auto_brim_on_both_plates() {
    check_resaved("tests/parity/belt-brim-fallback/auto-brim-on-both-plates.3mf");
}

#[test]
fn unsliced_saved_multi_plate_export_orient_matches_native_auto_brim_on_first_plate() {
    check_resaved("tests/parity/belt-brim-fallback/auto-brim-on-first-plate.3mf");
}

#[test]
fn unsliced_saved_multi_plate_export_orient_matches_native_auto_brim_on_second_plate() {
    check_resaved("tests/parity/belt-brim-fallback/auto-brim-on-second-plate.3mf");
}

#[test]
fn unsliced_saved_multi_plate_export_orient_matches_native_two_plates() {
    check_resaved("tests/parity/custom-gcode-overview/two-plates.3mf");
}

#[test]
fn unsliced_saved_multi_plate_export_orient_matches_native_selected_plate_absent() {
    check_resaved("tests/parity/object-layer-profiles/selected-plate-absent.3mf");
}

#[test]
fn unsliced_saved_multi_plate_export_orient_matches_native_selected_plate() {
    check_resaved("tests/parity/object-layer-profiles/selected-plate.3mf");
}

#[test]
fn unsliced_saved_multi_plate_export_orient_matches_native_align_cross_plate_two_objects() {
    check_resaved("tests/parity/planar-cut/align-cross-plate-two-objects.3mf");
}

#[test]
fn unsliced_saved_multi_plate_export_orient_matches_native_distribute_three_objects_two_plates() {
    check_resaved("tests/parity/planar-cut/distribute-three-objects-two-plates.3mf");
}

#[test]
fn unsliced_saved_multi_plate_export_orient_matches_native_default_scope() {
    check_resaved("tests/parity/shared-mesh-centering/default-scope.3mf");
}

#[test]
fn unsliced_saved_multi_plate_export_orient_matches_native_plate_local() {
    check_resaved("tests/parity/shared-mesh-centering/plate-local.3mf");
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

fn check_resaved(path: &str) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let tag = Path::new(path)
        .file_stem()
        .unwrap()
        .to_str()
        .unwrap()
        .to_owned();
    let root = runner.work_dir().join(format!("orient-resaved-{tag}"));
    let resaved = resave_native(&runner, &root, path);
    run_compare_source(&runner, &root, &resaved, &["--orient", "1"]);
}

fn resave_native(runner: &OrcaRunner, root: &Path, path: &str) -> std::path::PathBuf {
    let dir = root.join("native-resave");
    fs::create_dir_all(&dir).unwrap();
    fs::copy(repo_root().join(path), dir.join("saved.3mf")).unwrap();
    let result = std::process::Command::new(runner.bin())
        .current_dir(&dir)
        .env_remove("DISPLAY")
        .env_remove("WAYLAND_DISPLAY")
        .args(["--arrange", "0", "--export-3mf", "resaved.3mf", "saved.3mf"])
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "Native resave failed for {path} in {dir:?}: {}",
        String::from_utf8_lossy(&result.stderr)
    );
    dir.join("resaved.3mf")
}

fn run_compare(runner: &OrcaRunner, root: &Path, path: &str, orient: &[&str]) {
    let source = repo_root().join(path);
    run_compare_source(runner, root, &source, orient);
}

fn run_compare_source(runner: &OrcaRunner, root: &Path, source: &Path, orient: &[&str]) {
    let path = source.display();
    let export = |bin: &Path, label: &str| {
        let cwd = root.join(label);
        fs::create_dir_all(&cwd).unwrap();
        let name = source.file_name().unwrap().to_str().unwrap().to_owned();
        fs::copy(source, cwd.join(&name)).unwrap();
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
    let native = export(runner.bin(), "native");
    let ares = export(Path::new(env!("CARGO_BIN_EXE_ares")), "ares");
    compare_archive_members(&native, &ares, &root.join("ares/export.3mf"));
}
