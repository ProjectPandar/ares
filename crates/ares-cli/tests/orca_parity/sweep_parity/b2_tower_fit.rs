use super::{compare_refusal, temp_root};

use std::ffi::OsString;

use crate::runner::{OrcaRunner, repo_root};

fn profile(relative: &str) -> String {
    repo_root()
        .join("OrcaSlicer/resources/profiles")
        .join(relative)
        .display()
        .to_string()
}

#[test]
fn b2_st186_tower_fit_refuses_like_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = temp_root("sweep-b2-s186-");
    let machine = profile("Creality/machine/Creality K1 (0.4 nozzle).json");
    let process = profile("Creality/process/0.20mm Standard @Creality K1 (0.4 nozzle).json");
    let filament = profile("Creality/filament/Generic PLA HF @Creality.json");
    let model = repo_root().join("tests/parity/stl-closed-import-repair/wrong-authored-ascii.stl");
    let argv = [
        "--slice".into(),
        "0".into(),
        "--outputdir".into(),
        "out".into(),
        "--load-settings".into(),
        format!("{machine};{process}").into(),
        "--load-filaments".into(),
        format!("{filament};{filament}").into(),
        "--arrange".into(),
        "0".into(),
        "--bottom-surface-filament-id=2".into(),
        "--prime-tower-infill-gap=100%".into(),
        "--filament-loading-speed-start=5".into(),
        "--filament-retract-length-toolchange=2".into(),
        "--enable-prime-tower=1".into(),
        "--filament-stamping-distance=20".into(),
        "--filament-unloading-speed-start=120".into(),
        "--wipe-tower-extra-flow=120%".into(),
        model.into_os_string(),
    ]
    .map(OsString::from);
    compare_refusal(&runner, &root, &argv, 192);
}

#[test]
fn b2_s404_tower_before_bed_refuses_like_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = temp_root("sweep-b2-s404-");
    let machine = profile("BBL/machine/Bambu Lab H2D 0.4 nozzle.json");
    let process = profile("BBL/process/0.20mm Standard @BBL H2D.json");
    let pla = profile("BBL/filament/Bambu PLA Basic @BBL H2D.json");
    let petg = profile("BBL/filament/Bambu PETG Matte @BBL H2D 0.4 nozzle.json");
    let model = repo_root().join("tests/parity/stl-exact-repeated-corners/repeat-chain.stl");
    let argv = [
        "--slice".into(),
        "0".into(),
        "--outputdir".into(),
        "out".into(),
        "--load-settings".into(),
        format!("{machine};{process}").into(),
        "--load-filaments".into(),
        format!("{pla};{petg}").into(),
        "--enable-prime-tower=1".into(),
        "--arrange".into(),
        "0".into(),
        "--ooze-prevention=1".into(),
        "--bottom-surface-filament-id=2".into(),
        "--top-surface-filament-id=2".into(),
        "--bottom-layer-direction=0".into(),
        "--slow-down-layers=4".into(),
        "--toolchange-cyclic-first-layer=1".into(),
        "--preheat-time=10".into(),
        model.into_os_string(),
    ]
    .map(OsString::from);
    compare_refusal(&runner, &root, &argv, 192);
}

#[test]
fn b2_s018_tower_refuses_before_no_layers_like_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = temp_root("sweep-b2-s018-");
    let machine = profile("Prusa/machine/Prusa MK4S 0.4 nozzle.json");
    let process = profile("Prusa/process/0.20mm SPEED @MK4S 0.4.json");
    let filament = profile("Prusa/filament/Generic PLA @Prusa MK4S.json");
    let model = repo_root().join("OrcaSlicer/resources/profiles/BBL/bbl-3dp-X1.stl");
    let argv = [
        "--slice".into(),
        "0".into(),
        "--outputdir".into(),
        "out".into(),
        "--load-settings".into(),
        format!("{machine};{process}").into(),
        "--load-filaments".into(),
        format!("{filament};{filament};{filament}").into(),
        "--arrange".into(),
        "0".into(),
        "--top-surface-fill-order=outward".into(),
        "--support-filament=2".into(),
        "--enable-support=1".into(),
        "--filament-unloading-speed=60".into(),
        "--fuzzy-skin=external".into(),
        "--fuzzy-skin-point-distance=1.2".into(),
        "--scale".into(),
        "0.254".into(),
        model.into_os_string(),
    ]
    .map(OsString::from);
    compare_refusal(&runner, &root, &argv, 192);
}

#[test]
fn b2_mixed_3mf_stl_arrange_disabled_refuses_like_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = temp_root("sweep-b2-mixed-");
    let machine = profile("Creality/machine/Creality Ender-3 0.4 nozzle.json");
    let process = profile("Creality/process/0.20mm Standard @Creality Ender3 0.4.json");
    let filament = profile("Creality/filament/Generic PLA @Creality.json");
    let archive = repo_root().join("tests/parity/mixed-filament-runtime/gradient-tower.3mf");
    let model = repo_root().join("tests/parity/stl-exact-repeated-corners/repeat-chain.stl");
    let argv = [
        "--slice".into(),
        "0".into(),
        "--outputdir".into(),
        "out".into(),
        "--load-settings".into(),
        format!("{machine};{process}").into(),
        "--load-filaments".into(),
        format!("{filament};{filament}").into(),
        "--arrange".into(),
        "0".into(),
        archive.into_os_string(),
        model.into_os_string(),
    ]
    .map(OsString::from);
    compare_refusal(&runner, &root, &argv, 192);
}
