use std::{
    fs,
    process::{Command, Output},
};

use super::{default_placement::report, repeated_corner_closed::compare_in, write_native_presets};
use crate::{OrcaRunner, runner::repo_root};

#[test]
fn export_stl_retains_open_cube_facets_matches_native() {
    compare_in("tests/parity/cli-info", "cube10-open", true, true);
}

#[test]
fn export_stl_retains_open_remainder_after_degenerate_removal_matches_native() {
    compare_in("tests/parity/cli-info", "cube10-degenerate", false, true);
}

#[test]
fn export_stl_orients_tied_open_cube_reproducibly() {
    // Determinism ARD: tied orient picks verify Ares reproducibility only.
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = runner.work_dir();
    write_native_presets(root);
    let source = repo_root().join("tests/parity/cli-info/cube10-degenerate.stl");
    fs::copy(&source, root.join("cube10-degenerate.stl")).unwrap();
    let exported = "report/stl/obj_1_cube10-degenerate.stl";
    let mut outputs = Vec::new();
    for run in ["run1", "run2"] {
        let dir = root.join(format!("cube10-degenerate-orient-{run}"));
        fs::create_dir_all(dir.join("report")).unwrap();
        let Output { status, stderr, .. } = Command::new(env!("CARGO_BIN_EXE_ares"))
            .current_dir(&dir)
            .env_remove("DISPLAY")
            .env_remove("WAYLAND_DISPLAY")
            .args(["--orient", "1", "--outputdir", "report", "--export-stl"])
            .args([
                "--load-settings",
                "../machine.json;../process.json",
                "--load-filaments",
                "../filament.json",
                "../cube10-degenerate.stl",
            ])
            .output()
            .unwrap();
        fs::write(dir.join("stderr.log"), &stderr).unwrap();
        assert_eq!(
            status.code(),
            Some(0),
            "{run}: {}",
            String::from_utf8_lossy(&stderr)
        );
        outputs.push((
            fs::read(dir.join(exported)).unwrap(),
            report(&fs::read(dir.join("report/result.json")).unwrap()),
        ));
    }
    assert_eq!(outputs[0].0.len(), outputs[1].0.len(), "{exported}");
    assert_eq!(
        outputs[0]
            .0
            .iter()
            .zip(&outputs[1].0)
            .position(|(a, b)| a != b),
        None,
        "first differing byte in {exported}"
    );
    assert_eq!(
        outputs[0].1, outputs[1].1,
        "result report cube10-degenerate"
    );
}

#[test]
fn export_stl_retains_open_overhang_facets_matches_native() {
    compare_in("tests/parity", "overhang", true, true);
}

#[test]
fn export_stl_retains_open_sparse_facets_matches_native() {
    compare_in(
        "tests/profiles/filament-gcode-slots",
        "sparse-runtime",
        true,
        true,
    );
}

#[test]
fn export_stl_retains_overused_bridge_facets_matches_native() {
    compare_in("tests/parity/support-blocker-sliced", "bridge", true, true);
}

#[test]
fn export_stl_retains_open_duplicate_minimal_facets_matches_native() {
    compare_in("tests/parity/arrange-hull", "duplicate-minimal", true, true);
}
