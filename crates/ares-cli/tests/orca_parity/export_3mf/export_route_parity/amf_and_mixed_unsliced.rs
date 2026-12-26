//! Parity coverage for single AMF (`--export-3mf` and `--slice 0 --export-3mf`),
//! mixed-format multi-file unsliced `--export-3mf`, and leading saved 3MF + STL
//! trailing-input `is_bbl_3mf` settings parity (`OrcaSlicer.cpp:1728-1990,2770,2793,4039-4056,8081`).
use std::{fs, path::Path};

use super::{compare_3mf_export, run_side};
use crate::{
    case_support::export_3mf_sliced::compare_sliced_archives,
    native_wall_clock::result_comparison_bytes,
    runner::{OrcaRunner, repo_root},
};

fn ecc_presets() -> (String, String) {
    let repo = repo_root();
    let machine = repo.join(
        "OrcaSlicer/resources/profiles/Elegoo/machine/ECC/Elegoo Centauri Carbon 0.4 nozzle.json",
    );
    let tower = repo.join("tests/parity/stl-loaded-filament-ids-tower");
    let settings = format!(
        "{};{}",
        machine.display(),
        tower.join("process.json").display()
    );
    let filament = tower.join("filament_1.json").display().to_string();
    (settings, filament)
}

#[test]
fn single_amf_unsliced_and_sliced_export_3mf_match_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = runner.work_dir().join("amf-export-3mf");
    let dir = repo_root().join("tests/parity/export-stl-direct");
    let cube = fs::read(dir.join("cube.amf")).unwrap();
    let shifted = fs::read(dir.join("shifted.amf")).unwrap();
    let multi = fs::read(dir.join("multi.amf")).unwrap();

    for (case, name, bytes) in [
        ("cube-unsliced", "cube.amf", cube.as_slice()),
        ("shifted-unsliced", "shifted.amf", shifted.as_slice()),
        ("multi-unsliced", "multi.amf", multi.as_slice()),
    ] {
        compare_3mf_export(&root, &runner, case, &[], &[(name, bytes)]);
    }

    let (settings, filament) = ecc_presets();
    for (case, name, bytes) in [
        ("cube-slice0", "cube.amf", cube.as_slice()),
        ("multi-slice0", "multi.amf", multi.as_slice()),
    ] {
        let files: &[(&str, &[u8])] = &[(name, bytes)];
        let argv: Vec<String> = [
            "--slice",
            "0",
            "--load-settings",
            settings.as_str(),
            "--load-filaments",
            filament.as_str(),
            "--export-3mf",
            "out.3mf",
            name,
        ]
        .into_iter()
        .map(str::to_owned)
        .collect();
        let base = root.join(case);
        let (native, native_dir) = run_side(&base, "native", runner.bin(), &argv, files);
        assert!(
            native.status.success(),
            "Native {case}: {}",
            String::from_utf8_lossy(&native.stderr)
        );
        let (ares, ares_dir) = run_side(
            &base,
            "ares",
            Path::new(env!("CARGO_BIN_EXE_ares")),
            &argv,
            files,
        );
        assert!(
            ares.status.success(),
            "Ares {case}: {}",
            String::from_utf8_lossy(&ares.stderr)
        );
        compare_sliced_archives(&native_dir.join("out.3mf"), &ares_dir.join("out.3mf"));
        assert_eq!(
            result_comparison_bytes(&fs::read(ares_dir.join("result.json")).unwrap()),
            result_comparison_bytes(&fs::read(native_dir.join("result.json")).unwrap()),
            "result.json differs for {case}"
        );
    }
}

#[test]
fn mixed_format_unsliced_export_3mf_matches_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = runner.work_dir().join("mixed-format-unsliced");
    let repo = repo_root();
    let stl = fs::read(repo.join("tests/parity/two-loaded-filament-arrange/cube10.stl")).unwrap();
    let obj = fs::read(repo.join("tests/parity/export-stl-direct/cube.obj")).unwrap();
    let amf = fs::read(repo.join("tests/parity/export-stl-direct/cube.amf")).unwrap();
    let plain = fs::read(repo.join("tests/parity/convert-unit-inputs/plain.3mf")).unwrap();
    let saved = fs::read(repo.join("tests/parity/bbl-layer-object-labels/one-object.3mf")).unwrap();

    for (case, files) in [
        (
            "stl-obj",
            &[("cube10.stl", stl.as_slice()), ("cube.obj", &obj)][..],
        ),
        (
            "stl-amf",
            &[("cube10.stl", stl.as_slice()), ("cube.amf", &amf)][..],
        ),
        ("obj-obj", &[("a.obj", obj.as_slice()), ("b.obj", &obj)][..]),
        (
            "obj-stl",
            &[("cube.obj", obj.as_slice()), ("cube10.stl", &stl)][..],
        ),
        (
            "amf-stl",
            &[("cube.amf", amf.as_slice()), ("cube10.stl", &stl)][..],
        ),
        (
            "plain3mf-obj",
            &[("plain.3mf", plain.as_slice()), ("cube.obj", &obj)][..],
        ),
        (
            "saved3mf-obj",
            &[("one-object.3mf", saved.as_slice()), ("cube.obj", &obj)][..],
        ),
        (
            "saved3mf-stl-no-expand",
            &[("one-object.3mf", saved.as_slice()), ("cube10.stl", &stl)][..],
        ),
    ] {
        compare_3mf_export(&root, &runner, case, &[], files);
    }
}
