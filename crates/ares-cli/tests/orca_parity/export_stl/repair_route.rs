use std::{
    fs,
    path::Path,
    process::{Command, Output},
};

use super::{ares, compare, native, write_native_presets};
use crate::{OrcaRunner, runner::repo_root};

#[test]
fn cli_repair_stl_route_duplicate_minimal_refused() {
    compare_refused("tests/parity/arrange-hull/duplicate-minimal.stl");
}

#[test]
fn cli_repair_stl_route_cube10_degenerate_matches_native() {
    compare_covered("tests/parity/cli-info/cube10-degenerate.stl");
}

#[test]
fn cli_repair_stl_route_cube10_open_matches_native() {
    compare_covered("tests/parity/cli-info/cube10-open.stl");
}

#[test]
fn cli_repair_stl_route_overhang_matches_native() {
    compare_covered("tests/parity/overhang.stl");
}

#[test]
fn cli_repair_stl_route_contradiction_rollback_refused() {
    compare_refused("tests/parity/stl-closed-import-repair/contradiction-rollback.stl");
}

#[test]
fn cli_repair_stl_route_bridge_matches_native() {
    compare_covered("tests/parity/support-blocker-sliced/bridge.stl");
}

#[test]
fn cli_repair_stl_route_sparse_runtime_refused() {
    compare_refused("tests/profiles/filament-gcode-slots/sparse-runtime.stl");
}

#[test]
fn cli_repair_stl_route_disconnected_inward_matches_native() {
    compare_covered("tests/parity/stl-closed-import-repair/disconnected-inward.stl");
}

#[test]
fn cli_repair_stl_route_disconnected_opposite_matches_native() {
    compare_covered("tests/parity/stl-closed-import-repair/disconnected-opposite.stl");
}

#[test]
fn cli_repair_stl_route_disconnected_scaled_matches_native() {
    compare_covered("tests/parity/stl-closed-import-repair/disconnected-scaled.stl");
}

#[test]
fn cli_repair_stl_route_epsilon_adjacent_below_matches_native() {
    compare_covered("tests/parity/stl-closed-import-repair/epsilon-adjacent-below.stl");
}

#[test]
fn cli_repair_stl_route_epsilon_below_matches_native() {
    compare_covered("tests/parity/stl-closed-import-repair/epsilon-below.stl");
}

#[test]
fn cli_repair_stl_route_float_volume_matches_native() {
    compare_covered("tests/parity/stl-closed-import-repair/float-volume.stl");
}

#[test]
fn cli_repair_stl_route_excluded_high_valence_refused() {
    compare_refused("tests/parity/stl-closed-import-repair/excluded-high-valence.stl");
}

/// Raw `--repair` export bytes equal Native's on both routes.
fn compare_covered(relative: &str) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = runner.work_dir();
    write_native_presets(root);
    let name = Path::new(relative)
        .file_name()
        .unwrap()
        .to_string_lossy()
        .into_owned();
    fs::copy(repo_root().join(relative), root.join(&name)).unwrap();
    for plural in [false, true] {
        let _ = fs::remove_dir_all(root.join("native-true"));
        let _ = fs::remove_dir_all(root.join("ares-true"));
        let expected = native(&runner, &name, plural, true);
        let actual = ares(&runner, &name, plural, true);
        compare(&expected, &actual);
    }
}

/// Native exports a repaired mesh; Ares keeps refusing by name.
fn compare_refused(relative: &str) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = runner.work_dir();
    write_native_presets(root);
    let name = Path::new(relative)
        .file_name()
        .unwrap()
        .to_string_lossy()
        .into_owned();
    fs::copy(repo_root().join(relative), root.join(&name)).unwrap();
    for plural in [false, true] {
        let _ = fs::remove_dir_all(root.join("native-true"));
        let _ = fs::remove_dir_all(root.join("ares-true"));
        let expected = native(&runner, &name, plural, true);
        assert!(!expected.is_empty(), "{}", root.display());
        let out_root = root.join(format!("ares-refused-{plural}"));
        fs::create_dir_all(&out_root).unwrap();
        let mut cmd = Command::new(env!("CARGO_BIN_EXE_ares"));
        cmd.current_dir(&out_root)
            .args(["--arrange", "0", "--orient", "0", "--outputdir"])
            .arg(&out_root);
        if plural {
            cmd.arg("--export-stls").arg(out_root.join("custom/deep"));
        } else {
            cmd.arg("--export-stl");
        }
        let Output { status, stderr, .. } =
            cmd.arg("--repair").arg(root.join(&name)).output().unwrap();
        assert!(
            !status.success(),
            "ares unexpectedly succeeded: {}",
            out_root.display()
        );
        let stderr = String::from_utf8_lossy(&stderr);
        assert!(
            stderr.contains("unsupported STL repair"),
            "{stderr} at {}",
            out_root.display()
        );
        assert!(
            !out_root.join("stl").exists() && !out_root.join("custom").exists(),
            "{}",
            out_root.display()
        );
    }
}
