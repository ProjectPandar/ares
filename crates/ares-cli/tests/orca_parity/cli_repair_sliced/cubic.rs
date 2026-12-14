use std::path::PathBuf;

use super::{compare_input, exported_mesh, resaved_by_native};
use crate::{
    OrcaRunner, case_support::export_stl::repair_route::compare_synthetic_covered,
    runner::repo_root,
};

fn fixture(name: &str) -> PathBuf {
    repo_root().join(format!("tests/parity/hole-to-polyhole/{name}.3mf"))
}

// Re-save without repair to obtain the same input triangles on both routes.
fn raw(name: &str) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let (vertices, faces) =
        exported_mesh(runner.bin(), runner.work_dir(), "resave", &fixture(name));
    compare_synthetic_covered(&format!("{name}.stl"), &vertices, &faces);
}

fn sliced(name: &str) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let input = resaved_by_native(&runner, runner.work_dir(), &fixture(name));
    compare_input(&input, &["--repair", "--slice", "1"], None);
}

#[test]
fn cli_repair_cubic_block_hole_raw_matches_native() {
    raw("block-hole");
}

#[test]
fn cli_repair_cubic_block_hole_sliced_matches_native() {
    sliced("block-hole");
}

#[test]
fn cli_repair_cubic_block_hole_noisy_raw_matches_native() {
    raw("block-hole-noisy");
}

#[test]
fn cli_repair_cubic_block_hole_noisy_sliced_matches_native() {
    sliced("block-hole-noisy");
}

#[test]
fn cli_repair_cubic_twisted_43_sincos_raw_matches_native() {
    raw("twisted-43-sincos");
}

#[test]
fn cli_repair_cubic_twisted_43_sincos_sliced_matches_native() {
    sliced("twisted-43-sincos");
}

#[test]
fn cli_repair_cubic_untwisted_fine_radius_raw_matches_native() {
    raw("untwisted-fine-radius");
}

#[test]
fn cli_repair_cubic_untwisted_fine_radius_sliced_matches_native() {
    sliced("untwisted-fine-radius");
}
