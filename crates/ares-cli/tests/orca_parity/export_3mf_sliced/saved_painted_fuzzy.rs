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
fn fuzzy_painted_shared_mesh_matches_native() {
    compare_direct("saved-fuzzy-painted/fuzzshared.3mf");
}

#[test]
fn fuzzy_painted_two_objects_different_matches_native() {
    compare_direct("painted-fuzzy/stock-fuzzy-painted-two-objects-both-different.3mf");
}

#[test]
fn fuzzy_painted_multipart_shared_matches_native() {
    compare_direct("saved-fuzzy-painted/fuzzmultipart.3mf");
}

#[test]
fn fuzzy_painted_single_face_matches_native() {
    compare_direct("painted-fuzzy/stock-fuzzy-painted-face.3mf");
}

#[test]
fn fuzzy_painted_with_mmu_color_matches_native() {
    compare_direct("painted-fuzzy/stock-fuzzy-painted-prism-beam-mmu.3mf");
}

#[test]
fn fuzzy_painted_with_support_enforcer_paint_matches_native() {
    compare_direct("painted-fuzzy/stock-fuzzy-painted-support-painted-enforcer.3mf");
}

#[test]
fn fuzzy_painted_with_modifier_part_matches_native() {
    compare_direct("painted-fuzzy/stock-fuzzy-painted-modifier-fuzzy-settings.3mf");
}

#[test]
fn fuzzy_painted_with_negative_volume_matches_native() {
    compare_direct("painted-fuzzy/stock-fuzzy-painted-negative-volume.3mf");
}

#[test]
fn fuzzy_painted_with_support_blocker_volume_matches_native() {
    compare_direct("painted-fuzzy/stock-fuzzy-painted-support-volume-blocker.3mf");
}

#[test]
fn fuzzy_painted_with_two_instances_matches_native() {
    compare_direct("painted-fuzzy/stock-fuzzy-painted-two-instances.3mf");
}

#[test]
fn fuzzy_painted_with_two_model_parts_matches_native() {
    compare_direct("painted-fuzzy/stock-fuzzy-painted-two-model-parts.3mf");
}

#[test]
fn fuzzy_painted_with_custom_gcode_pause_matches_native() {
    compare_direct("painted-fuzzy/stock-fuzzy-painted-custom-gcode-pause.3mf");
}
