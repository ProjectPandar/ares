//! `AvoidCrossingPerimeters.cpp:738-759`: a travel touching a boundary counts
//! as a crossing, so belt-collinear travels keep the detour vertices.
//!
//! Fixture: `w1-375` case 167 with the two per-object metadata keys removed
//! so the baseline G-code is byte-equal and the support-layer collinear travel
//! is the only difference.

use std::{fs, path::Path, path::PathBuf};

use crate::{
    artifacts, golden::compare_ordered_bytes_generator_only,
    native_wall_clock::result_comparison_bytes, runner::OrcaRunner,
};

const INPUT: &[u8] = include_bytes!("../../../../tests/parity/belt-avoid-crossing/case_167.3mf");

#[test]
fn belt_reduce_crossing_wall_collinear_travel_matches_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = tempfile::Builder::new()
        .prefix("avoid-crossing-collinear-")
        .tempdir_in(artifacts::root_from_env().unwrap())
        .unwrap()
        .keep();
    let run = |bin: &Path, engine: &str| -> PathBuf {
        let cwd = root.join(engine).join("cwd");
        fs::create_dir_all(cwd.join("out")).unwrap();
        fs::write(cwd.join("input.3mf"), INPUT).unwrap();
        let _ = crate::case_support::invoke_cli(
            bin,
            &cwd,
            &[
                "--debug",
                "0",
                "--slice",
                "0",
                "--outputdir",
                "out",
                "input.3mf",
            ],
        );
        cwd
    };
    let native_cwd = run(runner.bin(), "native");
    let ares_cwd = run(Path::new(env!("CARGO_BIN_EXE_ares")), "ares");
    assert_eq!(
        fs::read(root.join("ares/exit")).unwrap(),
        fs::read(root.join("native/exit")).unwrap(),
        "exit code differs: {root:?}"
    );
    for channel in ["stdout.log", "stderr.log"] {
        assert_eq!(
            fs::read(root.join("native").join(channel)).unwrap(),
            fs::read(root.join("ares").join(channel)).unwrap(),
            "{channel} differs: {root:?}"
        );
    }
    assert_eq!(
        crate::case_support::cli_inventory(&ares_cwd),
        crate::case_support::cli_inventory(&native_cwd),
        "inventory differs: {root:?}"
    );
    for report in ["out/result.json"] {
        assert_eq!(
            result_comparison_bytes(&fs::read(ares_cwd.join(report)).unwrap()),
            result_comparison_bytes(&fs::read(native_cwd.join(report)).unwrap()),
            "{report} differs: {root:?}"
        );
    }
    let native = fs::read(native_cwd.join("out/plate_1.gcode")).unwrap();
    let ares = fs::read(ares_cwd.join("out/plate_1.gcode")).unwrap();
    compare_ordered_bytes_generator_only(&native, &ares)
        .unwrap_or_else(|error| panic!("whole G-code differs: {error}: {root:?}"));
}
