//! Parity coverage for sliced mixed-format multi-file `--slice 0 --export-3mf`
//! (`stl+obj`, `stl+amf`, `obj+obj`, `plain3mf+stl`, `saved3mf+stl`;
//! `OrcaSlicer.cpp:1728-1990,4039-4056,6423,8081`).
use std::{fs, path::Path};

use super::run_side;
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

fn compare_sliced_mixed(
    root: &Path,
    runner: &OrcaRunner,
    case: &str,
    extra: &[&str],
    files: &[(&str, &[u8])],
) {
    let argv: Vec<String> = ["--slice", "0"]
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
fn mixed_format_sliced_export_3mf_matches_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = runner.work_dir().join("mixed-format-sliced");
    let repo = repo_root();
    let stl = fs::read(repo.join("tests/parity/two-loaded-filament-arrange/cube10.stl")).unwrap();
    let obj = fs::read(repo.join("tests/parity/export-stl-direct/cube.obj")).unwrap();
    let amf = fs::read(repo.join("tests/parity/export-stl-direct/cube.amf")).unwrap();
    let plain = fs::read(repo.join("tests/parity/convert-unit-inputs/plain.3mf")).unwrap();
    let saved = fs::read(repo.join("tests/parity/bbl-layer-object-labels/one-object.3mf")).unwrap();

    let (settings, filament) = ecc_presets();
    let preset_args = [
        "--load-settings",
        settings.as_str(),
        "--load-filaments",
        filament.as_str(),
    ];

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
            "plain3mf-stl",
            &[("plain.3mf", plain.as_slice()), ("cube10.stl", &stl)][..],
        ),
    ] {
        compare_sliced_mixed(&root, &runner, case, &preset_args, files);
    }

    compare_sliced_mixed(
        &root,
        &runner,
        "saved3mf-stl",
        &[],
        &[("one-object.3mf", saved.as_slice()), ("cube10.stl", &stl)],
    );
}
