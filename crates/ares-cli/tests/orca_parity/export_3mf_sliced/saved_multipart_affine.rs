use std::{fs, path::Path};

use super::super::{comparator, invoke, read_members};
use crate::{OrcaRunner, native_wall_clock::result_comparison_bytes, runner::repo_root};

fn compare_direct(fixture: &str) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = runner.work_dir();
    let input = repo_root().join("tests/parity").join(fixture);
    let argv = ["--slice", "1", "--export-3mf", "out.3mf", "input.3mf"];
    let run = |bin: &Path, engine: &str| {
        let cwd = root.join(engine).join("cwd");
        fs::create_dir_all(&cwd).unwrap();
        fs::copy(&input, cwd.join("input.3mf")).unwrap();
        assert_eq!(
            invoke(bin, &cwd, &argv),
            Some(0),
            "{engine} sliced export failed for {fixture} in {cwd:?}"
        );
        let result = result_comparison_bytes(&fs::read(cwd.join("result.json")).unwrap());
        (result, read_members(&cwd.join("out.3mf")))
    };
    let native = run(runner.bin(), "native");
    let ares = run(Path::new(env!("CARGO_BIN_EXE_ares")), "ares");
    assert_eq!(native.0, ares.0, "slice report for {fixture}");
    comparator::compare_members(native.1, ares.1);
}

#[test]
fn multipart_rotated_matches_native() {
    compare_direct("saved-multipart-affine-instances/rotated.3mf");
}

#[test]
fn multipart_rotated_duplicate_matches_native() {
    compare_direct("saved-multipart-affine-instances/rotated-duplicate.3mf");
}

#[test]
fn multipart_scaled_matches_native() {
    compare_direct("saved-multipart-affine-instances/scaled.3mf");
}

#[test]
fn multipart_scaled_duplicate_matches_native() {
    compare_direct("saved-multipart-affine-instances/scaled-duplicate.3mf");
}

#[test]
fn multipart_auto_brim_group_assignment_matches_native() {
    compare_direct("auto-brim-exact-group-assignment/overlap-auto.3mf");
}

#[test]
fn multipart_auto_brim_object_adhesion_matches_native() {
    compare_direct("auto-brim-object-adhesion/auto_brim-pla.3mf");
}

#[test]
fn multipart_skirt_minlength_multitool_matches_native() {
    compare_direct("skirt-minlength-multitool/tools2-minimum10.3mf");
}

#[test]
fn multipart_absent_variant_keys_matches_native() {
    compare_direct("load-filament-variant-normalize/absent-variant-keys.3mf");
}

#[test]
fn affine_source_seam_variant_matches_native() {
    compare_direct("coints-comma-regression/seam-variant.3mf");
}

#[test]
fn affine_source_front_edge_cursor_matches_native() {
    compare_direct("front-edge-numeric-cursor/control.3mf");
}

#[test]
fn affine_source_spiral_lift_printable_area_matches_native() {
    compare_direct("spiral-lift-printable-area/front-edge-eager-arc-0.3mf");
}
