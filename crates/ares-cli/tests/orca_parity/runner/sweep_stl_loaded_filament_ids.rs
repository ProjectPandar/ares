#![cfg(target_os = "linux")]

//! `OrcaSlicer.cpp:1674,1928-1937,5729-5812` STL `--load-filament-ids`
//! tower sizing, seed position and arrangement
//! (spec: docs/architecture/stl-loaded-filament-ids-tower.md).

use std::{ffi::OsString, fs, path::Path};

use super::{OrcaRunner, sweep_cli_support::compare_cli};

const FIXTURE: &str = "tests/parity/stl-loaded-filament-ids-tower";

#[test]
fn stl_loaded_filament_ids_tower_and_arrangement_match_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = tempfile::Builder::new()
        .prefix("sweep-stl-loaded-filament-ids-")
        .tempdir_in(crate::artifacts::root_from_env().unwrap())
        .unwrap()
        .keep();
    let repo = super::repo_root();
    let profiles = repo.join("OrcaSlicer/resources/profiles");
    let machine = profiles.join("Elegoo/machine/ECC/Elegoo Centauri Carbon 0.4 nozzle.json");
    let fixture = repo.join(FIXTURE);
    let settings = format!(
        "{};{}",
        machine.display(),
        fixture.join("process.json").display()
    );
    let filaments = format!(
        "{};{}",
        fixture.join("filament_1.json").display(),
        fixture.join("filament_2.json").display()
    );
    let mut argv = vec![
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
        OsString::from("--load-filament-ids"),
        OsString::from("1,2"),
    ];
    for model in ["cube20.stl", "tree-roof-base.stl"] {
        argv.push(fixture.join(model).into_os_string());
    }
    compare_cli(Path::new(&root), &argv, &runner);
}

#[test]
fn obj_loaded_filament_id_matches_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = tempfile::Builder::new()
        .prefix("sweep-obj-loaded-filament-id-")
        .tempdir_in(crate::artifacts::root_from_env().unwrap())
        .unwrap()
        .keep();
    let repo = super::repo_root();
    let profiles = repo.join("OrcaSlicer/resources/profiles");
    let machine = profiles.join("Voron/machine/Voron 2.4 350 0.4 nozzle.json");
    let process = profiles.join("Voron/process/0.20mm Standard @Voron.json");
    let filament = profiles
        .join("OrcaFilamentLibrary/filament/Generic PLA @System.json")
        .display()
        .to_string();
    let settings = format!("{};{}", machine.display(), process.display());
    let argv = vec![
        OsString::from("--outputdir"),
        OsString::from("out"),
        OsString::from("--slice"),
        OsString::from("0"),
        OsString::from("--load-settings"),
        OsString::from(settings),
        OsString::from("--load-filaments"),
        OsString::from(format!("{filament};{filament}")),
        OsString::from("--arrange"),
        OsString::from("1"),
        OsString::from("--load-filament-ids"),
        OsString::from("2"),
        repo.join("tests/parity/export-stl-direct/cube.obj")
            .into_os_string(),
    ];
    compare_cli(Path::new(&root), &argv, &runner);
}

#[test]
fn two_plate_project_with_stl_loaded_filament_ids_matches_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = tempfile::Builder::new()
        .prefix("sweep-two-plate-stl-loaded-filament-ids-")
        .tempdir_in(crate::artifacts::root_from_env().unwrap())
        .unwrap()
        .keep();
    let repo = super::repo_root();
    let project = fs::read(repo.join("tests/parity/validation/print-bed-two-plates.3mf")).unwrap();
    let plain = super::profile_entry::plater_archive::rewrite_archive(&project, |name, text| {
        if name != "3D/3dmodel.model" {
            return None;
        }
        Some(
            text.replace(
                r#"<metadata name="Application">BambuStudio-02.06.00.51</metadata>"#,
                r#"<metadata name="Application">PrusaSlicer-2.8.1</metadata>"#,
            )
            .replace(r#" <metadata name="OrcaSlicer">2.4.2</metadata>"#, ""),
        )
    });
    let plain_path = root.join("two-plates-plain.3mf");
    fs::write(&plain_path, plain).unwrap();
    let profiles = repo.join("OrcaSlicer/resources/profiles");
    let machine = profiles.join("BBL/machine/Bambu Lab X2D 0.4 nozzle.json");
    let filament = profiles
        .join("BBL/filament/Bambu PLA Basic @BBL X2D 0.4 nozzle.json")
        .display()
        .to_string();
    let argv = vec![
        OsString::from("--outputdir"),
        OsString::from("out"),
        OsString::from("--slice"),
        OsString::from("0"),
        OsString::from("--load-settings"),
        machine.into_os_string(),
        OsString::from("--load-filaments"),
        OsString::from(format!("{filament};{filament}")),
        OsString::from("--arrange"),
        OsString::from("1"),
        OsString::from("--load-filament-ids"),
        OsString::from("1,2"),
        repo.join("tests/parity/stl-loaded-filament-ids-tower/cube20.stl")
            .into_os_string(),
        plain_path.into_os_string(),
    ];
    compare_cli(Path::new(&root), &argv, &runner);
}
