use std::fs;
use std::path::Path;

use super::{archive_members, compare_archive_members};
use crate::case_support::export_3mf_sliced_rejection::rewrite_project;
use crate::{OrcaRunner, runner::repo_root};

#[test]
fn unsliced_saved_single_object_export_arrange_matches_native_two_islands_off() {
    check("tests/parity/arachne-alternate-extra-wall/two-islands-off.3mf");
}

#[test]
fn unsliced_saved_single_object_export_arrange_matches_native_arachne_control() {
    check("tests/parity/arachne-extra-overhang/arachne-control.3mf");
}

#[test]
fn unsliced_saved_single_object_export_arrange_matches_native_short_step() {
    check("tests/parity/arachne-near-self-intersections/short-step.3mf");
}

#[test]
fn unsliced_saved_single_object_export_arrange_matches_native_quarter_auto() {
    check("tests/parity/auto-brim-rotated-instance/quarter-auto.3mf");
}

#[test]
fn unsliced_saved_single_object_export_arrange_matches_native_unrotated_auto() {
    check("tests/parity/auto-brim-rotated-instance/unrotated-auto.3mf");
}

#[test]
fn unsliced_saved_single_object_export_arrange_matches_native_three_holes() {
    check("tests/parity/classic_three_hole_wall_order/three_holes.3mf");
}

#[test]
fn unsliced_saved_single_object_export_arrange_matches_native_translated_volume() {
    check("tests/parity/3mf-resource-build/positive.3mf");
}

#[test]
fn unsliced_saved_single_object_export_arrange_matches_native_translated_offsets() {
    check("tests/parity/adaptive-cubic-bodies/k1-adaptive.3mf");
}

#[test]
fn unsliced_saved_single_object_export_arrange_matches_native_identity_control() {
    check("tests/adaptive/d15.3mf");
}

#[test]
fn unsliced_saved_multi_object_export_arrange_matches_native_translated_volumes() {
    check("tests/parity/arachne/default-prisms.3mf");
}

#[test]
fn unsliced_saved_multi_object_export_arrange_matches_native_contoured_control() {
    check("tests/parity/belt-contoured-toolpaths/control.3mf");
}

#[test]
fn unsliced_saved_multi_object_export_arrange_matches_native_belt_staggered() {
    check("tests/parity/belt-placement/staggered.3mf");
}

#[test]
fn unsliced_saved_multi_object_export_arrange_matches_native_belt_by_object() {
    check("tests/parity/belt-placement/by-object.3mf");
}

#[test]
fn unsliced_saved_multi_object_export_arrange_matches_native_belt_across() {
    check("tests/parity/belt-placement/across.3mf");
}

#[test]
fn unsliced_saved_multi_object_export_arrange_matches_native_crosshatch_target() {
    check("tests/parity/crosshatch-ordering/target.3mf");
}

#[test]
fn unsliced_saved_multi_object_export_arrange_matches_native_crosshatch_decim() {
    check("tests/parity/crosshatch-ordering/target-decim.3mf");
}

#[test]
fn unsliced_saved_multi_object_export_arrange_matches_native_overlap_auto() {
    check("tests/parity/auto-brim-exact-group-assignment/overlap-auto.3mf");
}

#[test]
fn unsliced_saved_single_object_export_without_arrange_matches_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = runner.work_dir().join("arrange-plain-control");
    run_compare(
        &runner,
        &root,
        "tests/parity/arachne-alternate-extra-wall/two-islands-off.3mf",
        &[],
    );
}

/// A saved project whose only instance is `printable="0"` and off-centre: the
/// CLI arranges its unprintable items on their own (`OrcaSlicer.cpp:6012`)
/// before moving them to the virtual bed after the last plate (`:6078-6087`).
#[test]
fn unsliced_saved_nonprintable_object_export_arrange_matches_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = runner.work_dir().join("arrange-nonprintable");
    fs::create_dir_all(&root).unwrap();
    let saved =
        fs::read(repo_root().join("tests/parity/arachne-alternate-extra-wall/two-islands-off.3mf"))
            .unwrap();
    let nonprintable = rewrite_project(&saved, |member, xml| {
        if member != "3D/3dmodel.model" {
            return xml.to_owned();
        }
        let item = " 110 110 0.6\" printable=\"1\"";
        assert_eq!(xml.matches(item).count(), 1);
        xml.replace(item, " 5 5 0.6\" printable=\"0\"")
    });
    let input = root.join("nonprintable.3mf");
    fs::write(&input, nonprintable).unwrap();
    run_compare(&runner, &root, input.to_str().unwrap(), &["--arrange", "1"]);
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
    let root = runner.work_dir().join(format!("arrange-{tag}"));
    run_compare(&runner, &root, path, &["--arrange", "1"]);
}

fn run_compare(runner: &OrcaRunner, root: &Path, path: &str, arrange: &[&str]) {
    let source = repo_root().join(path);
    let export = |bin: &Path, label: &str| {
        let cwd = root.join(label);
        fs::create_dir_all(&cwd).unwrap();
        let name = source.file_name().unwrap().to_str().unwrap().to_owned();
        fs::copy(&source, cwd.join(&name)).unwrap();
        let mut args: Vec<String> = arrange.iter().map(|flag| flag.to_string()).collect();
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
