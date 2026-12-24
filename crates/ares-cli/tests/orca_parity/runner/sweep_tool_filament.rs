#![cfg(target_os = "linux")]

//! `GCode/ToolOrdering.cpp:143-164`, `ExtrusionEntity.hpp:166-170` and
//! `GCode.cpp:7233-7252` tool filament selection
//! (spec: docs/architecture/tool-filament-gap-fill-walls.md).

use std::{ffi::OsString, path::Path};

use super::{OrcaRunner, sweep_cli_support::compare_cli};

#[test]
fn gap_fill_takes_the_surface_filament_matches_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = tempfile::Builder::new()
        .prefix("sweep-gap-fill-surface-filament-")
        .tempdir_in(crate::artifacts::root_from_env().unwrap())
        .unwrap()
        .keep();
    let repo = super::repo_root();
    let profiles = repo.join("OrcaSlicer/resources/profiles");
    let machine = profiles.join("Elegoo/machine/ECC/Elegoo Centauri Carbon 0.4 nozzle.json");
    let settings = format!(
        "{};{}",
        machine.display(),
        repo.join("tests/parity/gap-fill-surface-filament/process.json")
            .display()
    );
    let filaments = [
        "Elegoo/filament/ECC/Elegoo PLA @ECC.json",
        "Elegoo/filament/ECC/Elegoo PLA Marble @ECC.json",
        "Elegoo/filament/ECC/Elegoo PLA @ECC.json",
    ]
    .map(|path| profiles.join(path).display().to_string())
    .join(";");
    let argv = vec![
        OsString::from("--outputdir"),
        OsString::from("out"),
        OsString::from("--slice"),
        OsString::from("0"),
        OsString::from("--load-settings"),
        OsString::from(settings),
        OsString::from("--load-filaments"),
        OsString::from(filaments),
        repo.join("tests/parity/gap-fill-surface-filament/two_color_sphere_textured.obj")
            .into_os_string(),
    ];
    compare_cli(Path::new(&root), &argv, &runner);
}

#[test]
fn mixed_walls_split_by_inset_index_matches_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = tempfile::Builder::new()
        .prefix("sweep-mixed-wall-inset-index-")
        .tempdir_in(crate::artifacts::root_from_env().unwrap())
        .unwrap()
        .keep();
    let repo = super::repo_root();
    let profiles = repo.join("OrcaSlicer/resources/profiles");
    let machine = profiles.join("Snapmaker/machine/Snapmaker U1 (0.4 nozzle).json");
    let settings = format!(
        "{};{}",
        machine.display(),
        repo.join("tests/parity/wall-mixed-inset-id/process.json")
            .display()
    );
    let filament = profiles
        .join("Snapmaker/filament/Generic PLA @U1 0.4 nozzle.json")
        .display()
        .to_string();
    let filaments = format!("{filament};{filament}");
    let argv = vec![
        OsString::from("--outputdir"),
        OsString::from("out"),
        OsString::from("--slice"),
        OsString::from("0"),
        OsString::from("--load-settings"),
        OsString::from(settings),
        OsString::from("--load-filaments"),
        OsString::from(filaments),
        repo.join("OrcaSlicer/resources/profiles/MagicMaker/magicmaker_hotend.stl")
            .into_os_string(),
    ];
    compare_cli(Path::new(&root), &argv, &runner);
}

#[test]
fn fixed_order_surface_gap_fill_collection_matches_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = tempfile::Builder::new()
        .prefix("sweep-tool-ordering-gap-fill-")
        .tempdir_in(crate::artifacts::root_from_env().unwrap())
        .unwrap()
        .keep();
    let repo = super::repo_root();
    let profiles = repo.join("OrcaSlicer/resources/profiles");
    let machine = profiles.join("Elegoo/machine/ECC/Elegoo Centauri Carbon 0.4 nozzle.json");
    let settings = format!(
        "{};{}",
        machine.display(),
        repo.join("tests/parity/tool-ordering-gap-fill-collection/process.json")
            .display()
    );
    let filaments = [
        "Elegoo PLA @ECC.json",
        "Elegoo PLA Marble @ECC.json",
        "Elegoo PLA @ECC.json",
        "Elegoo PLA @ECC.json",
        "Elegoo PLA @ECC.json",
    ]
    .map(|path| {
        profiles
            .join("Elegoo/filament/ECC")
            .join(path)
            .display()
            .to_string()
    })
    .join(";");
    let argv = vec![
        OsString::from("--outputdir"),
        OsString::from("out"),
        OsString::from("--slice"),
        OsString::from("0"),
        OsString::from("--load-settings"),
        OsString::from(settings),
        OsString::from("--load-filaments"),
        OsString::from(filaments),
        OsString::from("--arrange"),
        OsString::from("1"),
        repo.join("tests/parity/gap-fill-surface-filament/two_color_sphere_textured.obj")
            .into_os_string(),
    ];
    compare_cli(Path::new(&root), &argv, &runner);
}
