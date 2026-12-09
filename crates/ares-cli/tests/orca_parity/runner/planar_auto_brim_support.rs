use ares_core::GenerationMetadata;

use super::{OrcaRunner, native_api_cli::NativeCase};

const AUTO_GRID: &[u8] =
    include_bytes!("../../../../../tests/parity/planar-auto-brim-support/auto-grid.3mf");
const AUTO_ORGANIC: &[u8] =
    include_bytes!("../../../../../tests/parity/planar-auto-brim-support/auto-organic.3mf");
const AUTO_UNSUPPORTED: &[u8] =
    include_bytes!("../../../../../tests/parity/planar-auto-brim-support/auto-no-support.3mf");
const OUTER_GRID: &[u8] =
    include_bytes!("../../../../../tests/parity/planar-auto-brim-support/outer-grid.3mf");

fn compare(project: &[u8], prefix: &str, has_support: bool) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let native = NativeCase::slice_live(&runner, project, prefix);
    let first_layer = native
        .native
        .lines()
        .skip_while(|line| *line != ";Z:0.2")
        .skip(1)
        .take_while(|line| !line.starts_with(";Z:"))
        .collect::<Vec<_>>();
    assert!(first_layer.contains(&";TYPE:Brim"));
    assert_eq!(first_layer.contains(&";TYPE:Support"), has_support);
    native.compare(GenerationMetadata::deterministic(2026, 8, 27, 0, 0, 0));
}

#[test]
fn automatic_brim_avoids_first_layer_grid_support() {
    compare(AUTO_GRID, "planar-auto-brim-grid-", true);
}

#[test]
fn automatic_brim_avoids_first_layer_organic_tree_support() {
    compare(AUTO_ORGANIC, "planar-auto-brim-organic-", true);
}

#[test]
fn automatic_brim_prints_without_support() {
    compare(AUTO_UNSUPPORTED, "planar-auto-brim-no-support-", false);
}

#[test]
fn fixed_outer_brim_avoids_first_layer_grid_support() {
    compare(OUTER_GRID, "planar-outer-brim-grid-", true);
}
