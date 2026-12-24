#![cfg(target_os = "linux")]

//! CLI edges of `--load-filament-ids`, `--clone-objects` and `--slice` with mixed
//! inputs (`OrcaSlicer.cpp:1742-1748, 1758, 2042-2045`, `PartPlate.cpp:3982-4034`).

use std::{ffi::OsString, fs, path::Path};

use super::{OrcaRunner, sweep_cli_support::compare_cli};
use crate::{
    case_support::{cli_inventory, cli_run as run},
    native_wall_clock::result_comparison_bytes,
};

fn compare_rejection(root: &Path, argv: &[OsString], runner: &OrcaRunner, expected: i32) {
    let native = run(runner.bin(), root, "native", argv);
    let ares = run(Path::new(env!("CARGO_BIN_EXE_ares")), root, "ares", argv);
    assert_eq!(
        native.status.code(),
        Some(expected),
        "Native exit at {root:?}: {}",
        String::from_utf8_lossy(&native.stderr)
    );
    assert_eq!(
        ares.status.code(),
        native.status.code(),
        "Ares exit at {root:?}: {}",
        String::from_utf8_lossy(&ares.stderr)
    );
    assert_eq!(ares.stdout, native.stdout, "stdout differs at {root:?}");
    assert_eq!(ares.stderr, native.stderr, "stderr differs at {root:?}");
    let native_cwd = root.join("native/cwd");
    let ares_cwd = root.join("ares/cwd");
    assert_eq!(
        cli_inventory(&ares_cwd),
        cli_inventory(&native_cwd),
        "inventory differs at {root:?}"
    );
    let native_report = fs::read(native_cwd.join("out/result.json")).unwrap();
    let ares_report = fs::read(ares_cwd.join("out/result.json")).unwrap();
    assert_eq!(
        result_comparison_bytes(&ares_report),
        result_comparison_bytes(&native_report),
        "result report differs at {root:?}"
    );
}

fn plain_two_plates(repo: &Path, root: &Path) -> std::path::PathBuf {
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
    let path = root.join("two-plates-plain.3mf");
    fs::write(&path, plain).unwrap();
    path
}

fn ender_profiles(repo: &Path) -> (OsString, String) {
    let profiles = repo.join("OrcaSlicer/resources/profiles");
    let machine = profiles.join("Creality/machine/Creality Ender-3 0.4 nozzle.json");
    let process = profiles.join("Creality/process/0.20mm Standard @Creality Ender3 0.4.json");
    let filament = profiles.join("Creality/filament/Creality Hyper PLA-CF @Ender-5Max-all.json");
    (
        OsString::from(format!("{};{}", machine.display(), process.display())),
        format!("{};{}", filament.display(), filament.display()),
    )
}

fn x2d_profiles(repo: &Path) -> (OsString, String) {
    let profiles = repo.join("OrcaSlicer/resources/profiles");
    let machine = profiles.join("BBL/machine/Bambu Lab X2D 0.4 nozzle.json");
    let filament = profiles.join("BBL/filament/Bambu PLA Basic @BBL X2D 0.4 nozzle.json");
    (
        machine.into_os_string(),
        format!("{};{}", filament.display(), filament.display()),
    )
}

#[test]
fn ender3_type2_two_filament_tower_matches_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = tempfile::Builder::new()
        .prefix("sweep-ender3-type2-tower-")
        .tempdir_in(crate::artifacts::root_from_env().unwrap())
        .unwrap()
        .keep();
    let repo = super::repo_root();
    let (settings, filaments) = ender_profiles(&repo);
    let argv = vec![
        OsString::from("--outputdir"),
        OsString::from("out"),
        OsString::from("--slice"),
        OsString::from("0"),
        OsString::from("--load-settings"),
        settings,
        OsString::from("--load-filaments"),
        OsString::from(filaments),
        OsString::from("--arrange"),
        OsString::from("1"),
        OsString::from("--load-filament-ids"),
        OsString::from("1,2"),
        repo.join("tests/parity/stl-loaded-filament-ids-tower/cube20.stl")
            .into_os_string(),
        repo.join("tests/parity/export-stl-direct/cube.obj")
            .into_os_string(),
    ];
    compare_cli(&root, &argv, &runner);
}

#[test]
fn first_3mf_with_loaded_filament_ids_or_clones_rejects_before_reading() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = tempfile::Builder::new()
        .prefix("sweep-first-3mf-rejects-")
        .tempdir_in(crate::artifacts::root_from_env().unwrap())
        .unwrap()
        .keep();
    let repo = super::repo_root();
    let bbl = repo.join("tests/parity/validation/print-bed-two-plates.3mf");
    let plain = plain_two_plates(&repo, &root);
    let stl = repo.join("tests/parity/stl-loaded-filament-ids-tower/cube20.stl");
    let missing = root.join("missing.stl");
    let (settings, filaments) = x2d_profiles(&repo);
    let base = || {
        vec![
            OsString::from("--outputdir"),
            OsString::from("out"),
            OsString::from("--slice"),
            OsString::from("0"),
            OsString::from("--load-settings"),
            settings.clone(),
            OsString::from("--load-filaments"),
            OsString::from(filaments.clone()),
            OsString::from("--arrange"),
            OsString::from("1"),
        ]
    };
    let cases: Vec<(&str, std::path::PathBuf, Vec<OsString>)> = vec![
        ("bbl-stl-ids", root.join("bbl-stl-ids"), {
            let mut argv = base();
            argv.extend([
                OsString::from("--load-filament-ids"),
                OsString::from("1,2"),
                bbl.clone().into_os_string(),
                stl.clone().into_os_string(),
            ]);
            argv
        }),
        ("plain-stl-ids", root.join("plain-stl-ids"), {
            let mut argv = base();
            argv.extend([
                OsString::from("--load-filament-ids"),
                OsString::from("1,2"),
                plain.into_os_string(),
                stl.clone().into_os_string(),
            ]);
            argv
        }),
        ("bbl-missing-ids", root.join("bbl-missing-ids"), {
            let mut argv = base();
            argv.extend([
                OsString::from("--load-filament-ids"),
                OsString::from("1,2"),
                bbl.clone().into_os_string(),
                missing.into_os_string(),
            ]);
            argv
        }),
        ("bbl-bbl-clone", root.join("bbl-bbl-clone"), {
            let mut argv = base();
            argv.extend([
                OsString::from("--clone-objects"),
                OsString::from("1,1"),
                bbl.clone().into_os_string(),
                bbl.clone().into_os_string(),
            ]);
            argv
        }),
    ];
    for (_, case_root, argv) in &cases {
        compare_rejection(case_root, argv, &runner, 254);
    }
}

#[test]
fn single_amf_loaded_filament_id_tower_matches_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = tempfile::Builder::new()
        .prefix("sweep-single-amf-tower-")
        .tempdir_in(crate::artifacts::root_from_env().unwrap())
        .unwrap()
        .keep();
    let repo = super::repo_root();
    let amf = repo.join("tests/parity/export-stl-direct/cube.amf");
    for (name, (settings, filaments)) in [
        ("ender3", ender_profiles(&repo)),
        ("x2d", x2d_profiles(&repo)),
    ] {
        let argv = vec![
            OsString::from("--outputdir"),
            OsString::from("out"),
            OsString::from("--slice"),
            OsString::from("0"),
            OsString::from("--load-settings"),
            settings,
            OsString::from("--load-filaments"),
            OsString::from(filaments),
            OsString::from("--arrange"),
            OsString::from("1"),
            OsString::from("--load-filament-ids"),
            OsString::from("2"),
            amf.clone().into_os_string(),
        ];
        compare_cli(&root.join(name), &argv, &runner);
    }
}

#[test]
fn slice_one_with_stl_and_plain_two_plate_3mf_matches_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = tempfile::Builder::new()
        .prefix("sweep-slice-one-plain-3mf-")
        .tempdir_in(crate::artifacts::root_from_env().unwrap())
        .unwrap()
        .keep();
    let repo = super::repo_root();
    let plain = plain_two_plates(&repo, &root);
    let stl = repo.join("tests/parity/stl-loaded-filament-ids-tower/cube20.stl");
    let (settings, filaments) = x2d_profiles(&repo);
    for (name, ids) in [("ids", Some("2,2")), ("no-ids", None)] {
        let mut argv = vec![
            OsString::from("--outputdir"),
            OsString::from("out"),
            OsString::from("--slice"),
            OsString::from("1"),
            OsString::from("--load-settings"),
            settings.clone(),
            OsString::from("--load-filaments"),
            OsString::from(filaments.clone()),
            OsString::from("--arrange"),
            OsString::from("1"),
        ];
        if let Some(ids) = ids {
            argv.extend([OsString::from("--load-filament-ids"), OsString::from(ids)]);
        }
        argv.push(stl.clone().into_os_string());
        argv.push(plain.clone().into_os_string());
        compare_rejection(&root.join(name), &argv, &runner, 250);
    }
}
