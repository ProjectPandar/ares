use std::fs;
use std::path::Path;
use std::process::Command;

use super::super::compare_archive_members;
use super::normalized_archive;
use crate::OrcaRunner;
use crate::runner::repo_root;

const FIRST: &str = "tests/parity/saved-nonordinary-volumes/modifier.3mf";
const SECOND: &str = "tests/parity/saved-extra-members/second_options.3mf";

fn invoke(bin: &Path, dir: &Path) -> std::process::Output {
    let path = dir.join("export.3mf");
    let _ = fs::remove_file(&path);
    Command::new(bin)
        .current_dir(dir)
        .env_remove("DISPLAY")
        .env_remove("WAYLAND_DISPLAY")
        .args([
            "--debug",
            "0",
            "--export-3mf",
            "export.3mf",
            "first.3mf",
            "second.3mf",
        ])
        .output()
        .unwrap()
}

#[test]
fn several_saved_projects_keep_second_metadata_like_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let dir = runner.work_dir().join("multiple-saved");
    fs::create_dir_all(&dir).unwrap();
    fs::copy(repo_root().join(FIRST), dir.join("first.3mf")).unwrap();
    fs::copy(repo_root().join(SECOND), dir.join("second.3mf")).unwrap();
    let path = dir.join("export.3mf");
    let native = invoke(runner.bin(), &dir);
    assert!(
        native.status.success(),
        "Native failed: {}",
        String::from_utf8_lossy(&native.stderr)
    );
    let expected = normalized_archive(&path);
    let ares = invoke(Path::new(env!("CARGO_BIN_EXE_ares")), &dir);
    assert!(
        ares.status.success(),
        "Ares failed: {}",
        String::from_utf8_lossy(&ares.stderr)
    );
    let actual = normalized_archive(&path);
    compare_archive_members(&expected, &actual, &path);
}
