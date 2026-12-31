use std::{fs, path::Path, process::Command};

use super::{OrcaRunner, archive_members, compare_archive_members};
use crate::runner::repo_root;

const FIXTURE: &str =
    "tests/parity/print-object-centering/transform-center-mirror-after-identity.3mf";

fn export(dir: &Path, bin: &Path, flags: &[&str]) -> std::process::Output {
    let path = dir.join("export.3mf");
    let _ = fs::remove_file(&path);
    Command::new(bin)
        .current_dir(dir)
        .env_remove("DISPLAY")
        .env_remove("WAYLAND_DISPLAY")
        .args(["--debug", "0", "--export-3mf", "export.3mf"])
        .args(flags)
        .arg("model.3mf")
        .output()
        .unwrap()
}

fn export_with_extra(dir: &Path, bin: &Path) -> std::process::Output {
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
            "model.3mf",
            "extra.stl",
        ])
        .output()
        .unwrap()
}

fn structural_members(path: &Path) -> Vec<(String, Vec<u8>)> {
    archive_members(path)
        .into_iter()
        .filter(|(name, _)| {
            !name.ends_with(".gcode")
                && !name.ends_with(".gcode.md5")
                && !(name.starts_with("Metadata/plate_") && name.ends_with(".json"))
                && name != "Metadata/slice_info.config"
        })
        .collect()
}

#[test]
fn mirrored_saved_build_transform_matches_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let dir = runner.work_dir().join("mirrored-saved-transform");
    fs::create_dir_all(&dir).unwrap();
    fs::copy(repo_root().join(FIXTURE), dir.join("model.3mf")).unwrap();
    let path = dir.join("export.3mf");

    let native = export(&dir, runner.bin(), &[]);
    assert!(
        native.status.success(),
        "{}",
        String::from_utf8_lossy(&native.stderr)
    );
    let expected = archive_members(&path);
    let ares = export(&dir, Path::new(env!("CARGO_BIN_EXE_ares")), &[]);
    assert_eq!(
        ares.status.code(),
        native.status.code(),
        "{}",
        String::from_utf8_lossy(&ares.stderr)
    );
    compare_archive_members(&expected, &archive_members(&path), &path);

    let native = export(&dir, runner.bin(), &["--slice", "0"]);
    assert_eq!(
        native.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&native.stderr)
    );
    let expected = structural_members(&path);
    let ares = export(
        &dir,
        Path::new(env!("CARGO_BIN_EXE_ares")),
        &["--slice", "0"],
    );
    assert_eq!(
        ares.status.code(),
        native.status.code(),
        "{}",
        String::from_utf8_lossy(&ares.stderr)
    );
    compare_archive_members(&expected, &structural_members(&path), &path);

    fs::copy(
        repo_root().join("tests/parity/cli-info/cube10-flipped.stl"),
        dir.join("extra.stl"),
    )
    .unwrap();
    let native = export_with_extra(&dir, runner.bin());
    assert!(
        native.status.success(),
        "{}",
        String::from_utf8_lossy(&native.stderr)
    );
    let expected = archive_members(&path);
    let ares = export_with_extra(&dir, Path::new(env!("CARGO_BIN_EXE_ares")));
    assert_eq!(
        ares.status.code(),
        native.status.code(),
        "{}",
        String::from_utf8_lossy(&ares.stderr)
    );
    compare_archive_members(&expected, &archive_members(&path), &path);
}
