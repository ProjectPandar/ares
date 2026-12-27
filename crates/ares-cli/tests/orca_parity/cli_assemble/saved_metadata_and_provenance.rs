//! `OrcaSlicer.cpp:4911-4936`, `bbs_3mf.cpp:2364-2365,8380`:
//! `--assemble` on saved BBL 3MFs preserves plate metadata (`bed_type`), omits
//! fabricated `source_*` attributes on modifier/negative volumes, preserves
//! `MODEL_PART` filename provenance, and expands multi-filament defaults in
//! unsliced `project_settings.config`.

use std::{fs, path::Path};

use super::{
    normalized_gcode,
    route_harness::{parity_fixture, run_ares, run_native},
};
use crate::{
    case_support::{
        export_3mf::{archive_members, compare_archive_members},
        export_3mf_sliced::compare_sliced_archives,
    },
    native_wall_clock::result_comparison_bytes,
    runner::OrcaRunner,
};

fn run_pair(
    runner: &OrcaRunner,
    prefix: &str,
    args: &[&str],
    expect_gcode: bool,
    expect_3mf: bool,
) {
    let tmp = tempfile::Builder::new().prefix(prefix).tempdir().unwrap();
    let n = tmp.path().join("native");
    let a = tmp.path().join("ares");
    fs::create_dir_all(&n).unwrap();
    fs::create_dir_all(&a).unwrap();

    let native = run_native(runner, &n, args);
    let ares = run_ares(&a, None, args);
    assert_eq!(native.code, Some(0), "native failed: {}", native.stderr);
    assert_eq!(
        ares.code, native.code,
        "exit mismatch:\nares stderr: {}\nnative stderr: {}",
        ares.stderr, native.stderr
    );
    assert_eq!(ares.stdout, native.stdout, "stdout mismatch");
    assert_eq!(ares.stderr, native.stderr, "stderr mismatch");
    if expect_gcode {
        assert_gcode_equal(&a.join("out/plate_1.gcode"), &n.join("out/plate_1.gcode"));
        assert_eq!(
            result_comparison_bytes(&fs::read(a.join("out/result.json")).unwrap()),
            result_comparison_bytes(&fs::read(n.join("out/result.json")).unwrap()),
            "result.json mismatch"
        );
    }
    if expect_3mf {
        let native_3mf = n.join("out/out.3mf");
        let ares_3mf = a.join("out/out.3mf");
        if expect_gcode {
            compare_sliced_archives(&native_3mf, &ares_3mf);
        } else {
            let native_members = archive_members(&native_3mf);
            let ares_members = archive_members(&ares_3mf);
            compare_archive_members(&ares_members, &native_members, tmp.path());
        }
    }
}

fn assert_gcode_equal(ares_path: &Path, native_path: &Path) {
    assert_eq!(
        normalized_gcode(ares_path),
        normalized_gcode(native_path),
        "plate_1.gcode mismatch"
    );
}

#[test]
fn assemble_saved_nonordinary_volumes_preserve_plate_bed_type_and_provenance() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let cube = parity_fixture("cube10.stl");
    let cube_str = cube.to_str().unwrap();

    let negative = parity_fixture("saved-nonordinary-volumes/negative.3mf");
    run_pair(
        &runner,
        "assemble-saved-negative-",
        &[
            "--assemble",
            "--slice",
            "1",
            "--export-3mf",
            "out.3mf",
            "--outputdir",
            "out",
            negative.to_str().unwrap(),
            cube_str,
        ],
        true,
        true,
    );

    for name in ["enforcer.3mf", "blocker.3mf"] {
        let saved = parity_fixture(&format!("saved-nonordinary-volumes/{name}"));
        run_pair(
            &runner,
            "assemble-saved-nonord-",
            &[
                "--assemble",
                "--slice",
                "1",
                "--outputdir",
                "out",
                saved.to_str().unwrap(),
                cube_str,
            ],
            true,
            false,
        );
    }
}

#[test]
fn assemble_saved_modifier_and_painted_3mf_export_matches_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let cube = parity_fixture("cube10.stl");
    let cube_str = cube.to_str().unwrap();

    let modifier = parity_fixture("modifier-bottom-shell/classic-equal.3mf");
    run_pair(
        &runner,
        "assemble-saved-modifier-",
        &[
            "--assemble",
            "--export-3mf",
            "out.3mf",
            "--outputdir",
            "out",
            modifier.to_str().unwrap(),
            cube_str,
        ],
        false,
        true,
    );

    let painted = parity_fixture("mixed-filament-runtime/painted-gradient.3mf");
    run_pair(
        &runner,
        "assemble-saved-painted-",
        &[
            "--assemble",
            "--export-3mf",
            "out.3mf",
            "--outputdir",
            "out",
            painted.to_str().unwrap(),
            cube_str,
        ],
        false,
        true,
    );
}
