#![cfg(target_os = "linux")]

use std::{fs, os::unix::fs::symlink, path::Path};

use serde_json::{Value, json};

use super::{SETTINGS, STL, invoke, read_members};
use crate::{OrcaRunner, presets::VendorProfiles, runner::repo_root};

const A1: &str = "Bambu Lab A1 0.4 nozzle";
const PLA_ID: &str = "OFoiVqVM";
const BAMBU_PLA_ID: &str = "GFA00";
const UNMAPPED: &str = "synthetic-unmapped";

#[test]
fn direct_bambu_export_uses_printer_catalog_tray_id() {
    check("BBL", A1, None, BAMBU_PLA_ID, false);
}

#[test]
fn saved_bambu_export_uses_printer_catalog_tray_id() {
    check("BBL", A1, None, BAMBU_PLA_ID, true);
}

#[test]
fn bambu_export_preserves_unmapped_tray_id() {
    check("BBL", A1, Some(UNMAPPED), UNMAPPED, false);
}

#[test]
fn non_bambu_export_preserves_orca_tray_id() {
    check(
        "Creality",
        "Creality Ender-3 0.4 nozzle",
        Some(PLA_ID),
        PLA_ID,
        false,
    );
}

fn check(vendor: &str, printer: &str, override_id: Option<&str>, expected: &str, saved: bool) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = runner.work_dir();
    let source = root.join("source/cwd");
    fs::create_dir_all(&source).unwrap();
    write_presets(&source, vendor, printer, override_id);
    fs::copy(
        repo_root().join("tests/parity/cube10.stl"),
        source.join(STL),
    )
    .unwrap();
    let install = root.join("install");
    fs::create_dir_all(install.join("bin")).unwrap();
    symlink(
        repo_root().join("OrcaSlicer/resources"),
        install.join("resources"),
    )
    .unwrap();
    let installed = install.join("bin/ares");
    fs::copy(env!("CARGO_BIN_EXE_ares"), &installed).unwrap();

    let files: &[&str] = if saved {
        let argv = [SETTINGS.as_slice(), &["--export-3mf", "saved.3mf", STL]].concat();
        assert_eq!(invoke(runner.bin(), &source, &argv), Some(0));
        &["saved.3mf"]
    } else {
        &[STL, "machine.json", "process.json", "filament.json"]
    };
    let mut argv = if saved { Vec::new() } else { SETTINGS.to_vec() };
    argv.extend(["--slice", "1", "--export-3mf", "export.3mf", files[0]]);
    for (side, bin) in [("native", runner.bin().as_path()), ("ares", &installed)] {
        let cwd = root.join(side).join("cwd");
        fs::create_dir_all(&cwd).unwrap();
        for file in files {
            fs::copy(source.join(file), cwd.join(file)).unwrap();
        }
        assert_eq!(invoke(bin, &cwd, &argv), Some(0), "{cwd:?}");
        let members = read_members(&cwd.join("export.3mf"));
        let payload = |name| {
            &members
                .iter()
                .find(|entry| entry.name == name)
                .unwrap()
                .bytes
        };
        let slice_info = std::str::from_utf8(payload("Metadata/slice_info.config")).unwrap();
        let filament = slice_info
            .lines()
            .find(|line| line.trim_start().starts_with("<filament "))
            .unwrap();
        assert!(
            filament.contains(&format!(" tray_info_idx=\"{expected}\" ")),
            "{cwd:?}: expected tray ID {expected:?}, got {filament}"
        );
        let settings: Value =
            serde_json::from_slice(payload("Metadata/project_settings.config")).unwrap();
        assert_eq!(
            settings["filament_ids"],
            json!([override_id.unwrap_or(PLA_ID)])
        );
    }
}

fn write_presets(dir: &Path, vendor: &str, printer: &str, override_id: Option<&str>) {
    let profiles =
        VendorProfiles::load(&repo_root().join("OrcaSlicer/resources/profiles"), vendor).unwrap();
    let process = profiles.compatible_process(printer).unwrap();
    let filament = if vendor == "BBL" {
        "Bambu PLA Basic @BBL A1".to_owned()
    } else {
        profiles.compatible_filament(printer).unwrap()
    };
    let mut filament = profiles.filament(&filament).unwrap();
    if let Some(id) = override_id {
        filament.insert("filament_id".into(), json!(id));
    }
    for (kind, mut fields) in [
        ("machine", profiles.machine(printer).unwrap()),
        ("process", profiles.process(&process).unwrap()),
        ("filament", filament),
    ] {
        fields.extend([
            ("type".into(), json!(kind)),
            ("from".into(), json!("system")),
            ("instantiation".into(), json!("true")),
        ]);
        fs::write(
            dir.join(format!("{kind}.json")),
            serde_json::to_vec(&fields).unwrap(),
        )
        .unwrap();
    }
}
