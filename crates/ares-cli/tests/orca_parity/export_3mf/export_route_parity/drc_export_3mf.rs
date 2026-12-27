//! Parity coverage for single and mixed-format Draco (`.drc`) `--export-3mf`
//! (unsliced & `--slice 0/1/2`; `OrcaSlicer.cpp:1728-1990,4039-4056,6423,8081`).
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

fn compare_sliced_drc(
    (root, runner): (&Path, &OrcaRunner),
    (case, selector): (&str, &str),
    extra: &[&str],
    files: &[(&str, &[u8])],
) {
    let argv: Vec<String> = ["--slice", selector]
        .into_iter()
        .chain(extra.iter().copied())
        .chain(["--export-3mf", "out.3mf"])
        .chain(files.iter().map(|(name, _)| *name))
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

#[test]
fn single_and_mixed_drc_unsliced_export_3mf_match_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = runner.work_dir().join("drc-unsliced-3mf");
    let repo = repo_root();
    let eb = fs::read(repo.join("tests/parity/drc/cube_edgebreaker.drc")).unwrap();
    let seq = fs::read(repo.join("tests/parity/drc/cube_sequential.drc")).unwrap();
    let benchy = fs::read(repo.join("OrcaSlicer/resources/handy_models/3DBenchy.drc")).unwrap();
    let stl = fs::read(repo.join("tests/parity/two-loaded-filament-arrange/cube10.stl")).unwrap();
    let obj = fs::read(repo.join("tests/parity/export-stl-direct/cube.obj")).unwrap();
    let amf = fs::read(repo.join("tests/parity/export-stl-direct/cube.amf")).unwrap();
    let plain = fs::read(repo.join("tests/parity/convert-unit-inputs/plain.3mf")).unwrap();
    let saved = fs::read(repo.join("tests/parity/bbl-layer-object-labels/one-object.3mf")).unwrap();

    for (case, extra, files) in [
        (
            "drc-eb-unsliced",
            &[][..],
            &[("cube_edgebreaker.drc", eb.as_slice())][..],
        ),
        (
            "drc-seq-unsliced",
            &[][..],
            &[("cube_sequential.drc", seq.as_slice())][..],
        ),
        (
            "drc-benchy-unsliced",
            &[][..],
            &[("3DBenchy.drc", benchy.as_slice())][..],
        ),
        (
            "drc-eb-slice2-unsliced",
            &["--slice", "2"][..],
            &[("cube_edgebreaker.drc", eb.as_slice())][..],
        ),
        (
            "drc-stl-unsliced",
            &[][..],
            &[
                ("cube_edgebreaker.drc", eb.as_slice()),
                ("cube10.stl", &stl),
            ][..],
        ),
        (
            "stl-drc-unsliced",
            &[][..],
            &[
                ("cube10.stl", stl.as_slice()),
                ("cube_edgebreaker.drc", &eb),
            ][..],
        ),
        (
            "drc-obj-unsliced",
            &[][..],
            &[("cube_edgebreaker.drc", eb.as_slice()), ("cube.obj", &obj)][..],
        ),
        (
            "drc-amf-unsliced",
            &[][..],
            &[("cube_edgebreaker.drc", eb.as_slice()), ("cube.amf", &amf)][..],
        ),
        (
            "drc-drc-unsliced",
            &[][..],
            &[
                ("cube_edgebreaker.drc", eb.as_slice()),
                ("cube_sequential.drc", &seq),
            ][..],
        ),
        (
            "plain3mf-drc-unsliced",
            &[][..],
            &[
                ("plain.3mf", plain.as_slice()),
                ("cube_edgebreaker.drc", &eb),
            ][..],
        ),
        (
            "saved3mf-drc-unsliced",
            &[][..],
            &[
                ("saved.3mf", saved.as_slice()),
                ("cube_edgebreaker.drc", &eb),
            ][..],
        ),
    ] {
        compare_3mf_export(&root, &runner, case, extra, files);
    }
}

#[test]
fn single_and_mixed_drc_sliced_export_3mf_match_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = runner.work_dir().join("drc-sliced-3mf");
    let repo = repo_root();
    let eb = fs::read(repo.join("tests/parity/drc/cube_edgebreaker.drc")).unwrap();
    let seq = fs::read(repo.join("tests/parity/drc/cube_sequential.drc")).unwrap();
    let stl = fs::read(repo.join("tests/parity/two-loaded-filament-arrange/cube10.stl")).unwrap();
    let plain = fs::read(repo.join("tests/parity/convert-unit-inputs/plain.3mf")).unwrap();
    let saved = fs::read(repo.join("tests/parity/bbl-layer-object-labels/one-object.3mf")).unwrap();

    let (settings, filament) = ecc_presets();
    let preset_args = [
        "--load-settings",
        settings.as_str(),
        "--load-filaments",
        filament.as_str(),
    ];

    compare_sliced_drc(
        (&root, &runner),
        ("drc-eb-slice0", "0"),
        &preset_args,
        &[("cube_edgebreaker.drc", &eb)],
    );
    compare_sliced_drc(
        (&root, &runner),
        ("drc-eb-slice1", "1"),
        &preset_args,
        &[("cube_edgebreaker.drc", &eb)],
    );
    compare_sliced_drc(
        (&root, &runner),
        ("drc-stl-slice0", "0"),
        &preset_args,
        &[("cube_edgebreaker.drc", &eb), ("cube10.stl", &stl)],
    );
    compare_sliced_drc(
        (&root, &runner),
        ("stl-drc-slice0", "0"),
        &preset_args,
        &[("cube10.stl", &stl), ("cube_edgebreaker.drc", &eb)],
    );
    compare_sliced_drc(
        (&root, &runner),
        ("drc-drc-slice0", "0"),
        &preset_args,
        &[("cube_edgebreaker.drc", &eb), ("cube_sequential.drc", &seq)],
    );
    compare_sliced_drc(
        (&root, &runner),
        ("plain3mf-drc-slice0", "0"),
        &preset_args,
        &[("plain.3mf", &plain), ("cube_edgebreaker.drc", &eb)],
    );
    compare_sliced_drc(
        (&root, &runner),
        ("saved3mf-drc-slice0", "0"),
        &[],
        &[("saved.3mf", &saved), ("cube_edgebreaker.drc", &eb)],
    );
}
