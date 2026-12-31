//! End-to-end parity for `--assemble --export-3mf` across STL, plain 3MF,
//! saved BBL 3MF, and `3MF + STL` inputs (unsliced and `--slice 1`), plus the
//! UB3 typed refusal (`CLI_PROJECT_EXPORT_ERROR`, exit 243) on multi-object or
//! multi-plate saved BBL 3MFs without `--arrange 1`
//! (`OrcaSlicer.cpp:4911-4936,5627,6389,7340-7405`, `bbs_3mf.cpp:8585-8601`).

use std::{
    fs,
    io::{Cursor, Read, Write},
    path::{Path, PathBuf},
};

use serde_json::Value;

use super::route_harness::{parity_fixture, preset_paths, run_ares, run_native};
use crate::{
    case_support::{
        export_3mf::{archive_members, compare_archive_members},
        export_3mf_sliced::compare_sliced_archives,
    },
    golden::compare_ordered_bytes_generator_only,
    native_wall_clock::result_comparison_bytes,
    runner::OrcaRunner,
};

fn pair_dirs(name: &str) -> (tempfile::TempDir, PathBuf, PathBuf) {
    let dir = tempfile::Builder::new()
        .prefix(&format!("assemble-3mf-{name}-"))
        .tempdir()
        .unwrap();
    let n = dir.path().join("native");
    let a = dir.path().join("ares");
    fs::create_dir_all(&n).unwrap();
    fs::create_dir_all(&a).unwrap();
    (dir, n, a)
}

fn two_plate_saved_3mf() -> Vec<u8> {
    let bytes = fs::read(parity_fixture("bbl-layer-object-labels/two-object.3mf")).unwrap();
    let mut zin = zip::ZipArchive::new(Cursor::new(bytes)).unwrap();
    let mut out = Cursor::new(Vec::new());
    {
        let mut zout = zip::ZipWriter::new(&mut out);
        for index in 0..zin.len() {
            let mut entry = zin.by_index(index).unwrap();
            let name = entry.name().to_owned();
            let mut data = Vec::new();
            entry.read_to_end(&mut data).unwrap();
            let updated = match name.as_str() {
                "3D/3dmodel.model" => String::from_utf8(data)
                    .unwrap()
                    .replace("128 122 5", "435.2 122 5")
                    .into_bytes(),
                "Metadata/model_settings.config" => {
                    let mut text = String::from_utf8(data).unwrap();
                    let start = text.rfind("    <model_instance>").unwrap();
                    let end = text.find("  </plate>").unwrap();
                    let moved = text[start..end].to_owned();
                    text.replace_range(
                        start..end,
                        &format!(
                            "  </plate>\n  <plate>\n    <metadata key=\"plater_id\" value=\"2\"/>\n    <metadata key=\"plater_name\" value=\"\"/>\n    <metadata key=\"locked\" value=\"false\"/>\n{moved}"
                        ),
                    );
                    text.into_bytes()
                }
                _ => data,
            };
            let options = zip::write::SimpleFileOptions::default()
                .compression_method(zip::CompressionMethod::Deflated);
            zout.start_file(name, options).unwrap();
            zout.write_all(&updated).unwrap();
        }
        zout.finish().unwrap();
    }
    out.into_inner()
}

fn compare_export(runner: &OrcaRunner, label: &str, args: &[&str], sliced: bool) {
    let (_tmp, n, a) = pair_dirs(label);
    compare_export_in(runner, label, (&n, &a), args, sliced);
}

fn compare_export_in(
    runner: &OrcaRunner,
    label: &str,
    (n, a): (&Path, &Path),
    args: &[&str],
    sliced: bool,
) {
    let native = run_native(runner, n, args);
    let ares = run_ares(a, None, args);
    assert_eq!(
        native.code,
        Some(0),
        "{label}: native failed: {}",
        native.stderr
    );
    assert_eq!(
        ares.code,
        Some(0),
        "{label}: ares failed (rc={:?}): {}",
        ares.code,
        ares.stderr
    );
    assert_eq!(ares.stderr, native.stderr, "{label}: stderr");
    let native_keys: Vec<_> = native.files.keys().cloned().collect();
    let ares_keys: Vec<_> = ares.files.keys().cloned().collect();
    assert_eq!(ares_keys, native_keys, "{label}: output inventory");
    assert_eq!(
        result_comparison_bytes(&ares.files["result.json"]),
        result_comparison_bytes(&native.files["result.json"]),
        "{label}: result.json"
    );
    for (name, expected) in &native.files {
        if name.ends_with(".gcode") {
            compare_ordered_bytes_generator_only(expected, &ares.files[name])
                .unwrap_or_else(|err| panic!("{label} {name}: {err}"));
        }
    }
    let native_3mf = n.join("out/out.3mf");
    let ares_3mf = a.join("out/out.3mf");
    if sliced {
        compare_sliced_archives(&native_3mf, &ares_3mf);
    } else {
        compare_archive_members(
            &archive_members(&native_3mf),
            &archive_members(&ares_3mf),
            &ares_3mf,
        );
    }
}

#[test]
fn assemble_export_3mf_stl_and_plain_match_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let (settings, filament) = preset_paths();
    let cube = parity_fixture("cube10.stl").display().to_string();
    let overhang = parity_fixture("overhang.stl").display().to_string();
    let plain = parity_fixture("convert-unit-inputs/plain.3mf")
        .display()
        .to_string();
    for (label, sliced, extra, inputs) in [
        ("1stl-unsliced", false, &[][..], vec![cube.as_str()]),
        (
            "1stl-slice1",
            true,
            &["--slice", "1"][..],
            vec![cube.as_str()],
        ),
        (
            "2stl-unsliced",
            false,
            &[][..],
            vec![cube.as_str(), overhang.as_str()],
        ),
        (
            "2stl-slice1",
            true,
            &["--slice", "1"][..],
            vec![cube.as_str(), overhang.as_str()],
        ),
        ("plain-unsliced", false, &[][..], vec![plain.as_str()]),
        (
            "plain-slice1",
            true,
            &["--slice", "1"][..],
            vec![plain.as_str()],
        ),
    ] {
        let mut args = vec!["--debug", "0"];
        args.extend_from_slice(extra);
        args.extend_from_slice(&[
            "--assemble",
            "--export-3mf",
            "out.3mf",
            "--load-settings",
            &settings,
            "--load-filaments",
            &filament,
        ]);
        args.extend(inputs);
        compare_export(&runner, label, &args, sliced);
    }
}

#[test]
fn assemble_export_3mf_saved_and_mixed_match_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let x1c = parity_fixture("adaptive-cubic-bodies/x1c-adaptive.3mf")
        .display()
        .to_string();
    let bbl2 = parity_fixture("bbl-layer-object-labels/two-object.3mf")
        .display()
        .to_string();
    let cube = parity_fixture("cube10.stl").display().to_string();

    compare_export(
        &runner,
        "bbl1obj-noarr-unsliced",
        &[
            "--debug",
            "0",
            "--assemble",
            "--export-3mf",
            "out.3mf",
            &x1c,
        ],
        false,
    );
    compare_export(
        &runner,
        "bbl2obj-arr1-unsliced",
        &[
            "--debug",
            "0",
            "--assemble",
            "--arrange",
            "1",
            "--export-3mf",
            "out.3mf",
            &bbl2,
        ],
        false,
    );
    compare_export(
        &runner,
        "bbl2obj-arr1-slice1",
        &[
            "--debug",
            "0",
            "--slice",
            "1",
            "--assemble",
            "--arrange",
            "1",
            "--export-3mf",
            "out.3mf",
            &bbl2,
        ],
        true,
    );
    let (_tmp, n, a) = pair_dirs("bbl2p-arr1-slice1");
    let two_plate = two_plate_saved_3mf();
    fs::write(n.join("project.3mf"), &two_plate).unwrap();
    fs::write(a.join("project.3mf"), &two_plate).unwrap();
    compare_export_in(
        &runner,
        "bbl2p-arr1-slice1",
        (&n, &a),
        &[
            "--debug",
            "0",
            "--slice",
            "1",
            "--assemble",
            "--arrange",
            "1",
            "--export-3mf",
            "out.3mf",
            "project.3mf",
        ],
        true,
    );
    compare_export(
        &runner,
        "3mf-plus-stl-unsliced",
        &[
            "--debug",
            "0",
            "--assemble",
            "--export-3mf",
            "out.3mf",
            &bbl2,
            &cube,
        ],
        false,
    );
    compare_export(
        &runner,
        "3mf-plus-stl-slice1",
        &[
            "--debug",
            "0",
            "--slice",
            "1",
            "--assemble",
            "--export-3mf",
            "out.3mf",
            &bbl2,
            &cube,
        ],
        true,
    );
}

#[test]
fn assemble_export_3mf_saved_without_arrange_refuses_ub3() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let bbl2 = parity_fixture("bbl-layer-object-labels/two-object.3mf")
        .display()
        .to_string();

    // Multi-object saved BBL 3MF without --arrange 1: Native writes UB object_id="32767".
    // Ares returns typed refusal CLI_PROJECT_EXPORT_ERROR (exit 243, return_code -13).
    {
        let (_tmp, _n, a) = pair_dirs("ub3-bbl2obj-unsliced");
        let ares = run_ares(
            &a,
            None,
            &[
                "--debug",
                "0",
                "--assemble",
                "--export-3mf",
                "out.3mf",
                &bbl2,
            ],
        );
        assert_eq!(ares.code, Some(243), "ub3-bbl2obj: stderr={}", ares.stderr);
        assert!(!a.join("out/out.3mf").exists(), "ub3-bbl2obj wrote out.3mf");
        let report: Value = serde_json::from_slice(&ares.files["result.json"]).unwrap();
        assert_eq!(report["return_code"], -13, "ub3-bbl2obj return_code");
    }

    // Two-plate saved BBL 3MF without --arrange 1: same UB3 typed refusal.
    {
        let (_tmp, _n, a) = pair_dirs("ub3-bbl2p-unsliced");
        fs::write(a.join("project.3mf"), two_plate_saved_3mf()).unwrap();
        let ares = run_ares(
            &a,
            None,
            &[
                "--debug",
                "0",
                "--assemble",
                "--export-3mf",
                "out.3mf",
                "project.3mf",
            ],
        );
        assert_eq!(ares.code, Some(243), "ub3-bbl2p: stderr={}", ares.stderr);
        assert!(!a.join("out/out.3mf").exists(), "ub3-bbl2p wrote out.3mf");
        let report: Value = serde_json::from_slice(&ares.files["result.json"]).unwrap();
        assert_eq!(report["return_code"], -13, "ub3-bbl2p return_code");
    }

    // With --slice 1 without --arrange 1, out-of-bed failure (206) occurs before export.
    {
        let (_tmp, n, a) = pair_dirs("ub3-bbl2obj-slice1");
        let args = [
            "--debug",
            "0",
            "--slice",
            "1",
            "--assemble",
            "--export-3mf",
            "out.3mf",
            &bbl2,
        ];
        let native = run_native(&runner, &n, &args);
        let ares = run_ares(&a, None, &args);
        assert_eq!(native.code, Some(206));
        assert_eq!(ares.code, Some(206));
        assert!(!a.join("out/out.3mf").exists());
        assert_eq!(
            result_comparison_bytes(&ares.files["result.json"]),
            result_comparison_bytes(&native.files["result.json"]),
            "ub3-bbl2obj-slice1 result.json"
        );
    }
}

#[test]
fn assemble_saved_project_with_loaded_filaments_refreshes_values_like_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let (_settings, filament) = preset_paths();
    let loaded = format!("{filament};{filament}");
    let project = parity_fixture("bbl-layer-object-labels/two-object.3mf")
        .display()
        .to_string();
    for (label, sliced, extra) in [
        ("saved-load-filaments-unsliced", false, &[][..]),
        ("saved-load-filaments-slice1", true, &["--slice", "1"][..]),
    ] {
        let mut args = vec![
            "--debug",
            "0",
            "--assemble",
            "--arrange",
            "1",
            "--export-3mf",
            "out.3mf",
            "--load-filaments",
            &loaded,
        ];
        args.extend_from_slice(extra);
        args.push(&project);
        compare_export(&runner, label, &args, sliced);
    }
}
