use std::fs;
use std::path::Path;
use std::process::Command;

use super::{archive_members, compare_archive_members};
use crate::{OrcaRunner, runner::repo_root};

#[test]
fn unsliced_saved_bambu_model_config_without_project_settings_matches_native() {
    check_saved_model_config(&[]);
}

#[test]
fn unsliced_saved_bambu_model_config_without_project_settings_repaired_matches_native() {
    check_saved_model_config(&["--repair"]);
}

fn check_saved_model_config(flags: &[&str]) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    const FILE: &str = "bambu-model-config.3mf";
    let dir = runner.work_dir();
    fs::copy(
        repo_root()
            .join("tests/parity/three-mf-geometry-import")
            .join(FILE),
        dir.join(FILE),
    )
    .unwrap();
    let path = dir.join("export.3mf");
    let invoke = |bin: &Path| {
        Command::new(bin)
            .current_dir(dir)
            .env_remove("DISPLAY")
            .env_remove("WAYLAND_DISPLAY")
            .args(flags)
            .args(["--export-3mf", "export.3mf", FILE])
            .output()
            .unwrap()
    };
    let native = invoke(runner.bin());
    assert!(
        native.status.success(),
        "Native export failed in {}: {}",
        dir.display(),
        String::from_utf8_lossy(&native.stderr)
    );
    let expected = archive_members(&path);
    fs::remove_file(&path).unwrap();
    let ares = invoke(Path::new(env!("CARGO_BIN_EXE_ares")));
    assert!(
        ares.status.success(),
        "export failed in {}: {}",
        dir.display(),
        String::from_utf8_lossy(&ares.stderr)
    );
    compare_archive_members(&expected, &archive_members(&path), &path);
}
