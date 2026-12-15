//! OrcaSlicer 2.5.0 `SupportSpotsGenerator.cpp:132–200` and
//! `GCode/ExtrusionProcessor.hpp:647–708` propagate curl across layers.

use std::fs;

use crate::{
    OrcaRunner, artifacts,
    runner::{
        native_api_cli::{NativeCase, sha},
        stages::{self, Stage},
    },
};

#[test]
fn vertical_shrinkage_compensation() {
    compare("filament_shrinkage_compensation_z", "150%");
}

#[test]
fn severe_overhang_speed() {
    compare("overhang_4_4_speed", "15");
}

#[test]
fn precise_outer_wall_disabled() {
    compare("precise_outer_wall", "0");
}

#[test]
fn external_scarf() {
    compare("seam_slope_type", "external");
}

#[test]
fn finer_wall_resolution() {
    compare("wall_maximum_resolution", "0.25");
}

#[test]
fn outer_wall_first() {
    compare("wall_sequence", "outer wall/inner wall");
}

fn compare(key: &str, value: &str) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let stock = include_bytes!("../../../../tests/parity/adaptive-cubic-bodies/mk4-stock.3mf");
    assert_eq!(
        sha(stock),
        "6f46e288bcfca5a18be1e44fab089ac2cbac70542c6ee173ad5492bc19084814"
    );
    let root = tempfile::Builder::new()
        .prefix(&format!("curl-save-{key}-"))
        .tempdir_in(artifacts::root_from_env().unwrap())
        .unwrap()
        .keep();
    fs::write(root.join("stock.3mf"), stock).unwrap();
    let flag = format!("--{}={value}", key.replace('_', "-"));
    for args in [
        vec!["--export-3mf", "saved.3mf", "stock.3mf"],
        vec!["--export-3mf", "override.3mf", &flag, "saved.3mf"],
    ] {
        stages::run_live(
            runner.bin(),
            args.into_iter().map(str::to_owned),
            Stage::Export,
            &root,
        )
        .unwrap();
    }
    let project = fs::read(root.join("override.3mf")).unwrap();
    let case =
        NativeCase::slice_live_with_selector(&runner, &project, &format!("curl-{key}-"), "1");
    assert!(case.native.contains(&format!("; {key} = {value}\n")));
    case.compare(ares_core::GenerationMetadata::deterministic(
        2026, 12, 15, 0, 0, 0,
    ));
}
