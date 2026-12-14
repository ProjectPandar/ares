use std::{fs, path::Path};

use super::super::export_3mf_sliced::invoke;
use super::{archive_members, saved_multi_object};
use crate::{OrcaRunner, runner::repo_root};

#[test]
fn missing_matrix_and_short_multipliers_are_completed_for_both_heads() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let path = "tests/parity/belt-placement/independent-heads-standard.3mf";
    let input = fs::read(repo_root().join(path)).unwrap();
    saved_multi_object::check(&runner, runner.work_dir(), &input);
}

#[test]
fn mixed_nozzle_volume_types_refresh_the_stored_flush_matrix() {
    compare_settings("tests/parity/cli-nozzle-volume-type/h2c-mixed-flow.3mf");
}

#[test]
fn unchanged_nozzle_volume_types_preserve_the_stored_flush_matrix() {
    compare_settings("tests/parity/bbl-type1-tower/h2c-0.6-two-heads.3mf");
}

#[test]
fn dual_head_export_completes_missing_preset_columns() {
    compare_settings("tests/ksr_fdmtest_v4/ksr_fdmtest_v4.project.3mf");
}

fn compare_settings(path: &str) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let input = fs::read(repo_root().join(path)).unwrap();
    let settings = |bin: &Path, label: &str| {
        let cwd = runner.work_dir().join(label).join("cwd");
        fs::create_dir_all(&cwd).unwrap();
        fs::write(cwd.join("input.3mf"), &input).unwrap();
        let args = ["--export-3mf", "export.3mf", "input.3mf"];
        assert_eq!(invoke(bin, &cwd, &args), Some(0), "export in {cwd:?}");
        archive_members(&cwd.join("export.3mf"))
            .into_iter()
            .find(|(name, _)| name == "Metadata/project_settings.config")
            .unwrap()
            .1
    };
    let native = settings(runner.bin(), "native");
    let ares = settings(Path::new(env!("CARGO_BIN_EXE_ares")), "ares");
    assert!(native == ares, "project settings differ for {path}");
}
