use super::{resave_native, run_compare_source_filtered};
use crate::OrcaRunner;

const EXACT: &[&str] = &[
    "tests/parity/painted-fuzzy/stock-fuzzy-painted-prime-tower-two-filaments.3mf",
    "tests/parity/saved-nonordinary-volumes/modifier.3mf",
    "tests/parity/saved-multipart-affine-instances/rotated-duplicate.3mf",
    "tests/parity/print-order-as-obj-list/three-instance-default.3mf",
    "tests/parity/bbl-type1-tower/support-caps-change-filament-extruder.3mf",
    "tests/parity/bed-type-selection/textured-pei.3mf",
    "tests/parity/sequential-first-layer-nozzle-temperature/second-tool.3mf",
    "tests/parity/validation/allow-mix-temp/mixed.3mf",
];

const PREVIEWS: &[&str] = &[
    "tests/parity/seam-position-random/x1c-seam-position-random.3mf",
    "tests/parity/per-head-retraction-column/x2d_pla_variant_order_stream.3mf",
    "tests/parity/validation/print-bed-two-plates.3mf",
];

#[test]
fn unsliced_saved_filament_orient_matches_native_exact() {
    for &path in EXACT {
        check(path, false);
    }
}

#[test]
fn unsliced_saved_filament_orient_matches_native_previews() {
    for &path in PREVIEWS {
        check(path, true);
    }
}

#[test]
fn unsliced_saved_orient_matches_native_part_matrix_precision() {
    check("tests/parity/cli-saved-unsliced-overrides/saved.3mf", true);
}

#[test]
fn unsliced_saved_orient_matches_native_first_instance_bed_drop() {
    check(
        "tests/parity/saved-multipart-affine-instances/scaled-duplicate.3mf",
        false,
    );
}

fn check(path: &str, ignore_project_settings: bool) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let tag = path.replace(['/', '.'], "-");
    let root = runner.work_dir().join(format!("orient-filament-{tag}"));
    let resaved = resave_native(&runner, &root, path);
    run_compare_source_filtered(
        &runner,
        &root,
        &resaved,
        &["--orient", "1"],
        ignore_project_settings,
    );
}
