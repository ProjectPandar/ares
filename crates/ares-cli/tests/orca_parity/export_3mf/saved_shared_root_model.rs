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

fn invoke(bin: &Path, dir: &Path, flags: &[&str]) -> std::process::Output {
    let path = dir.join("export.3mf");
    let _ = fs::remove_file(&path);
    Command::new(bin)
        .current_dir(dir)
        .env_remove("DISPLAY")
        .env_remove("WAYLAND_DISPLAY")
        .args(["--debug", "0"])
        .args(flags)
        .args(["--export-3mf", "export.3mf", "input.3mf"])
        .output()
        .unwrap()
}

#[test]
fn root_model_shared_meshes_match_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = runner.work_dir().join("root-model-shared");
    for (index, project) in PROJECTS.iter().enumerate() {
        let bytes = fs::read(repo_root().join(project)).unwrap();
        for (label, flags) in [("unsliced", &[][..]), ("sliced", &["--slice", "0"][..])] {
            let dir = root.join(format!("{index}-{label}"));
            fs::create_dir_all(&dir).unwrap();
            fs::write(dir.join("input.3mf"), &bytes).unwrap();
            let path = dir.join("export.3mf");
            let native = invoke(runner.bin(), &dir, flags);
            assert!(
                native.status.success(),
                "Native failed for {project}/{label}: {}",
                String::from_utf8_lossy(&native.stderr)
            );
            let expected = normalized_archive(&path);
            let ares = invoke(Path::new(env!("CARGO_BIN_EXE_ares")), &dir, flags);
            assert_eq!(
                ares.status.code(),
                native.status.code(),
                "Ares failed for {project}/{label}: {}",
                String::from_utf8_lossy(&ares.stderr)
            );
            let actual = normalized_archive(&path);
            compare_archive_members(&expected, &actual, &path);
        }
    }
}
