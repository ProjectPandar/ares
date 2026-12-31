//! `PrintConfig.cpp:3669-3671`: absent `filament_ids` defaults to an empty
//! `ConfigOptionStrings()` list, not one empty element.

use std::{fs, process::Command};

use crate::{native_environment, orca_job_appdir};

const SPARSE_PROJECT: &[u8] = include_bytes!(
    "../../../../tests/parity/validation/print-volume-circle-sparse-input-read-failure.3mf"
);

#[test]
fn saved_settings_export_keeps_absent_filament_ids_empty() {
    let Some(binary) = native_environment::binary("ARES_ORCA_BIN") else {
        return;
    };
    let artifacts = native_environment::value("ARES_PARITY_ARTIFACT_ROOT").unwrap();
    fs::create_dir_all(&artifacts).unwrap();
    let root = tempfile::Builder::new()
        .prefix("export-empty-filament-ids-")
        .tempdir_in(artifacts)
        .unwrap()
        .keep();
    let input = root.join("input.3mf");
    fs::write(&input, SPARSE_PROJECT).unwrap();
    let native_dir = root.join("native");
    let ares_dir = root.join("ares");
    fs::create_dir(&native_dir).unwrap();
    fs::create_dir(&ares_dir).unwrap();
    let appdir = orca_job_appdir::job_appdir(native_dir.join("app"));
    let native = Command::new(binary)
        .current_dir(&native_dir)
        .env("ORCA_250_JOB_APPDIR", &appdir)
        .env("ORCA_JOB_APPDIR", &appdir)
        .arg("--datadir")
        .arg(native_dir.join("data"))
        .args(["--export-settings", "s.json"])
        .arg(&input)
        .output()
        .unwrap();
    assert!(native.status.success(), "{native:?}");
    let actual = Command::new(env!("CARGO_BIN_EXE_ares"))
        .current_dir(&ares_dir)
        .args(["--export-settings", "s.json"])
        .arg(&input)
        .output()
        .unwrap();
    assert!(actual.status.success(), "{actual:?}; {:?}", root);
    assert_eq!(
        fs::read(ares_dir.join("s.json")).unwrap(),
        fs::read(native_dir.join("s.json")).unwrap(),
        "settings differ; {:?}",
        root
    );
    let native_text = fs::read_to_string(native_dir.join("s.json")).unwrap();
    assert!(native_text.contains("\"filament_ids\": [],"));
}
