//! A saved project whose config has no `filament_settings_id` keeps zero
//! filaments on re-export (`OrcaSlicer.cpp:1823,1893,2528-2529,3202-3205`).

use std::fs;
use std::path::Path;
use std::process::Command;

use super::{archive_members, compare_archive_members};
use crate::{OrcaRunner, runner::repo_root};

#[test]
fn unsliced_saved_zero_filament_export_matches_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = runner.work_dir().join("zero-filaments");
    let source = root.join("source");
    fs::create_dir_all(&source).unwrap();
    fs::copy(
        repo_root().join("tests/parity/export-stl-plain-raw/plain.3mf"),
        source.join("plain.3mf"),
    )
    .unwrap();
    export(
        runner.bin(),
        &source,
        &["--arrange", "0", "--export-3mf", "saved.3mf", "plain.3mf"],
    );
    let saved = source.join("saved.3mf");
    let settings = archive_members(&saved)
        .into_iter()
        .find(|(name, _)| name == "Metadata/project_settings.config")
        .unwrap()
        .1;
    let settings = String::from_utf8(settings).unwrap();
    assert!(
        !settings.contains("\"filament_settings_id\"") && settings.contains("\"filament_ids\": []"),
        "seed at {saved:?} is not a zero-filament project"
    );
    let reexport = |bin: &Path, label: &str| {
        let cwd = root.join(label);
        fs::create_dir_all(&cwd).unwrap();
        fs::copy(&saved, cwd.join("saved.3mf")).unwrap();
        export(bin, &cwd, &["--export-3mf", "export.3mf", "saved.3mf"]);
        archive_members(&cwd.join("export.3mf"))
    };
    let native = reexport(runner.bin(), "native");
    let ares = reexport(Path::new(env!("CARGO_BIN_EXE_ares")), "ares");
    compare_archive_members(&native, &ares, &root.join("ares/export.3mf"));
}

fn export(bin: &Path, cwd: &Path, args: &[&str]) {
    let result = crate::runner::native_command::output(
        Command::new(bin)
            .current_dir(cwd)
            .env_remove("DISPLAY")
            .env_remove("WAYLAND_DISPLAY")
            .args(args),
    );
    assert!(
        result.status.success(),
        "{bin:?} failed in {cwd:?}: {}",
        String::from_utf8_lossy(&result.stderr)
    );
}
