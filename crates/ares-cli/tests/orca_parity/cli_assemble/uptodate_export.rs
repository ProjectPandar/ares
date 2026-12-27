//! `OrcaSlicer.cpp:2778,3510,7340-7405`:
//! `--assemble --uptodate --export-3mf` (both unsliced and with `--slice 1`)
//! refreshes the saved BBL 3MF's presets from the installed system catalog
//! before assembling and exporting.

use std::fs;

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

#[test]
fn assemble_uptodate_export_3mf_refreshes_saved_presets_matching_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let tmp = tempfile::Builder::new()
        .prefix("assemble-uptodate-3mf-")
        .tempdir()
        .unwrap();
    let saved = parity_fixture("orca_cli_ender3.3mf");
    let cube = parity_fixture("cube10.stl");
    let saved_str = saved.to_str().unwrap();
    let cube_str = cube.to_str().unwrap();

    for (label, sliced) in [("unsliced", false), ("sliced", true)] {
        let n = tmp.path().join(format!("native-{label}"));
        let a = tmp.path().join(format!("ares-{label}"));
        fs::create_dir_all(&n).unwrap();
        fs::create_dir_all(&a).unwrap();

        let mut args = vec!["--assemble", "--uptodate"];
        if sliced {
            args.extend(["--slice", "1"]);
        }
        args.extend([
            "--export-3mf",
            "out.3mf",
            "--outputdir",
            "out",
            saved_str,
            cube_str,
        ]);

        let native = run_native(&runner, &n, &args);
        let ares = run_ares(&a, None, &args);
        assert_eq!(native.code, Some(0), "{label} native: {}", native.stderr);
        assert_eq!(ares.code, native.code, "{label} exit: {}", ares.stderr);
        assert_eq!(ares.stdout, native.stdout, "{label} stdout mismatch");
        assert_eq!(ares.stderr, native.stderr, "{label} stderr mismatch");

        if sliced {
            assert_eq!(
                normalized_gcode(&a.join("out/plate_1.gcode")),
                normalized_gcode(&n.join("out/plate_1.gcode")),
                "{label} plate_1.gcode mismatch"
            );
            assert_eq!(
                result_comparison_bytes(&fs::read(a.join("out/result.json")).unwrap()),
                result_comparison_bytes(&fs::read(n.join("out/result.json")).unwrap()),
                "{label} result.json mismatch"
            );
            compare_sliced_archives(&n.join("out/out.3mf"), &a.join("out/out.3mf"));
        } else {
            let native_members = archive_members(&n.join("out/out.3mf"));
            let ares_members = archive_members(&a.join("out/out.3mf"));
            compare_archive_members(&ares_members, &native_members, tmp.path());
        }
    }
}
