use std::fs;
use std::path::Path;
use std::process::Command;

use super::super::compare_archive_members;
use super::normalized_archive;
use crate::OrcaRunner;
use crate::runner::repo_root;

const PROJECTS: [&str; 2] = [
    "tests/parity/three-mf-geometry-import/bambu-future-format.3mf",
    "tests/parity/three-mf-geometry-import/bambu-versioned-components.3mf",
];

fn invoke(bin: &Path, dir: &Path, first: &str, second: &str) -> std::process::Output {
    let path = dir.join("export.3mf");
    let _ = fs::remove_file(&path);
    let tmp = dir.join("tmp");
    fs::create_dir_all(&tmp).unwrap();
    Command::new(bin)
        .current_dir(dir)
        .env("TMPDIR", &tmp)
        .env_remove("DISPLAY")
        .env_remove("WAYLAND_DISPLAY")
        .args(["--debug", "0", "--export-3mf", "export.3mf", first, second])
        .output()
        .unwrap()
}

#[test]
fn mixed_bbl_multi_instance_export_matches_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = runner.work_dir().join("mixed-bbl-instances");
    for (index, project) in PROJECTS.iter().enumerate() {
        let dir = root.join(index.to_string());
        fs::create_dir_all(&dir).unwrap();
        fs::copy(repo_root().join(project), dir.join("in.3mf")).unwrap();
        fs::copy(
            repo_root().join("tests/parity/cli-info/cube10-flipped.stl"),
            dir.join("extra.stl"),
        )
        .unwrap();
        let path = dir.join("export.3mf");
        let native = invoke(runner.bin(), &dir, "in.3mf", "extra.stl");
        assert!(
            native.status.success(),
            "Native failed for {project}: {}",
            String::from_utf8_lossy(&native.stderr)
        );
        let expected = normalized_archive(&path);
        let ares = invoke(
            Path::new(env!("CARGO_BIN_EXE_ares")),
            &dir,
            "in.3mf",
            "extra.stl",
        );
        assert!(
            ares.status.success(),
            "Ares failed for {project}: {}",
            String::from_utf8_lossy(&ares.stderr)
        );
        let actual = normalized_archive(&path);
        compare_archive_members(&expected, &actual, &path);
    }
}
