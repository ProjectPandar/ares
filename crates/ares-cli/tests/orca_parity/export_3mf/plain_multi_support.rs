//! Shared helpers for unsliced and multi-input `--export-3mf` route tests.
use super::super::{OrcaRunner, archive_members, compare_archive_members};
use crate::load_settings_cli::preset_files;
use crate::native_wall_clock::result_comparison_bytes;
use crate::runner::repo_root;
use std::fs;
use std::io::{Cursor, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use zip::{ZipArchive, ZipWriter, write::SimpleFileOptions};
pub(super) fn plain() -> Vec<u8> {
    fs::read(repo_root().join("tests/parity/export-stl-plain-raw/plain.3mf")).unwrap()
}
pub(super) fn plain_b() -> Vec<u8> {
    let mut members = zip_members(&plain());
    for (name, bytes) in &mut members {
        if name == "3D/3dmodel.model" {
            *bytes = br#"<?xml version="1.0" encoding="UTF-8"?><model unit="millimeter" xml:lang="en-US" xmlns="http://schemas.microsoft.com/3dmanufacturing/core/2015/02"><resources><object id="1" name="b.stl" type="model"><mesh><vertices><vertex x="0" y="0" z="0"/><vertex x="24" y="0" z="0"/><vertex x="0" y="9" z="0"/><vertex x="0" y="0" z="15"/></vertices><triangles><triangle v1="0" v2="1" v3="2"/><triangle v1="0" v2="2" v3="3"/><triangle v1="2" v2="1" v3="3"/><triangle v1="1" v2="0" v3="3"/></triangles></mesh></object></resources><build><item objectid="1"/></build></model>"#.to_vec();
        }
    }
    zip_write(&members)
}

pub(super) fn plain_b_two() -> Vec<u8> {
    let mut members = zip_members(&plain_b());
    for (name, bytes) in &mut members {
        if name == "3D/3dmodel.model" {
            let text = String::from_utf8(bytes.clone()).unwrap();
            *bytes = text
                .replacen(
                    "<build><item objectid=\"1\"/></build>",
                    r#"<build><item objectid="1"/><item objectid="1" transform="1 0 0 0 1 0 0 0 1 40 0 0"/></build>"#,
                    1,
                )
                .into_bytes();
        }
    }
    zip_write(&members)
}
pub(super) fn plain_b_embedded(runner: &OrcaRunner, root: &Path, bbl_tags: bool) -> Vec<u8> {
    let saved = zip_members(&saved_base(runner, root));
    let config = saved
        .iter()
        .find(|(name, _)| name == "Metadata/project_settings.config")
        .unwrap();
    let mut members = zip_members(&plain_b());
    if bbl_tags {
        for (name, bytes) in &mut members {
            if name == "3D/3dmodel.model" {
                let text = String::from_utf8(bytes.clone()).unwrap();
                *bytes = text
                    .replacen(
                        "<resources>",
                        r#"<metadata name="Application">BambuStudio-2.4.0</metadata><metadata name="OrcaSlicer">2.3.2</metadata><resources>"#,
                        1,
                    )
                    .into_bytes();
            }
        }
    }
    members.push((
        "Metadata/project_settings.config".to_owned(),
        config.1.clone(),
    ));
    zip_write(&members)
}

pub(super) fn presets(root: &Path) -> (String, String) {
    let dir = root.join("presets");
    fs::create_dir_all(&dir).unwrap();
    let paths = preset_files(&dir, "Creality", "Creality Ender-3 0.4 nozzle");
    let settings = format!("{};{}", paths[0], paths[1]);
    (settings, paths[2].clone())
}

pub(super) fn zip_members(bytes: &[u8]) -> Vec<(String, Vec<u8>)> {
    let mut zip = ZipArchive::new(Cursor::new(bytes)).unwrap();
    (0..zip.len())
        .map(|index| {
            let mut member = zip.by_index(index).unwrap();
            let mut out = Vec::new();
            member.read_to_end(&mut out).unwrap();
            (member.name().to_owned(), out)
        })
        .collect()
}

pub(super) fn zip_write(members: &[(String, Vec<u8>)]) -> Vec<u8> {
    let mut zip = ZipWriter::new(Cursor::new(Vec::new()));
    for (name, bytes) in members {
        zip.start_file(name, SimpleFileOptions::default()).unwrap();
        zip.write_all(bytes).unwrap();
    }
    zip.finish().unwrap().into_inner()
}

pub(super) fn saved_base(runner: &OrcaRunner, root: &Path) -> Vec<u8> {
    let dir = root.join("fixture-saved");
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("plain.3mf"), plain()).unwrap();
    let (settings, filament) = presets(root);
    let app = root.join("fixture-saved-app");
    let output = crate::runner::native_command::output(
        Command::new(runner.bin())
            .current_dir(&dir)
            .env_remove("DISPLAY")
            .env_remove("WAYLAND_DISPLAY")
            .env("ORCA_250_JOB_APPDIR", &app)
            .env("ORCA_JOB_APPDIR", &app)
            .args([
                "--load-settings",
                &settings,
                "--load-filaments",
                &filament,
                "--export-3mf",
                "saved.3mf",
                "plain.3mf",
            ]),
    );
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    fs::read(dir.join("saved.3mf")).unwrap()
}

pub(super) fn saved_asymmetric(runner: &OrcaRunner, root: &Path) -> Vec<u8> {
    let dir = root.join("fixture-saved-b");
    fs::create_dir_all(&dir).unwrap();
    fs::write(
        dir.join("fresh.stl"),
        fs::read(repo_root().join("tests/parity/stl-export-orient/fresh.stl")).unwrap(),
    )
    .unwrap();
    let (settings, filament) = presets(root);
    let app = root.join("fixture-saved-b-app");
    let output = crate::runner::native_command::output(
        Command::new(runner.bin())
            .current_dir(&dir)
            .env_remove("DISPLAY")
            .env_remove("WAYLAND_DISPLAY")
            .env("ORCA_250_JOB_APPDIR", &app)
            .env("ORCA_JOB_APPDIR", &app)
            .args([
                "--load-settings",
                &settings,
                "--load-filaments",
                &filament,
                "--export-3mf",
                "saved.3mf",
                "fresh.stl",
            ]),
    );
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    fs::read(dir.join("saved.3mf")).unwrap()
}

pub(super) fn saved_without_volumes(runner: &OrcaRunner, root: &Path) -> Vec<u8> {
    let mut members = zip_members(&saved_base(runner, root));
    for (name, bytes) in &mut members {
        if name.starts_with("3D/Objects/") && name.ends_with(".model") {
            let text = String::from_utf8(bytes.clone()).unwrap();
            let start = text.find("<mesh>").unwrap();
            let end = text.find("</mesh>").unwrap() + "</mesh>".len();
            *bytes = format!("{}{}", &text[..start], &text[end..]).into_bytes();
        }
    }
    zip_write(&members)
}

pub(super) fn embedded_plain(
    runner: &OrcaRunner,
    root: &Path,
    key: &str,
    value: serde_json::Value,
) -> Vec<u8> {
    let saved = zip_members(&saved_base(runner, root));
    let settings = saved
        .iter()
        .find(|(name, _)| name == "Metadata/project_settings.config")
        .unwrap();
    let mut config: serde_json::Value = serde_json::from_slice(&settings.1).unwrap();
    config[key] = value;
    let mut members = zip_members(&plain());
    members.push((
        "Metadata/project_settings.config".to_owned(),
        serde_json::to_vec(&config).unwrap(),
    ));
    zip_write(&members)
}

pub(super) fn export(
    base: &Path,
    side: &str,
    bin: &Path,
    args: &[&str],
    files: &[(&str, &[u8])],
) -> (Output, PathBuf) {
    let cwd = base.join(side);
    fs::create_dir_all(&cwd).unwrap();
    for (name, bytes) in files {
        fs::write(cwd.join(name), bytes).unwrap();
    }
    let appdir = base.join(format!("{side}-app"));
    let output = crate::runner::native_command::output(
        Command::new(bin)
            .current_dir(&cwd)
            .env_remove("DISPLAY")
            .env_remove("WAYLAND_DISPLAY")
            .env("ORCA_250_JOB_APPDIR", &appdir)
            .env("ORCA_JOB_APPDIR", &appdir)
            .args(args),
    );
    (output, cwd)
}

pub(super) fn matches_native(
    root: &Path,
    runner: &OrcaRunner,
    case: &str,
    args: &[&str],
    files: &[(&str, &[u8])],
) {
    let argv: Vec<&str> = args
        .iter()
        .copied()
        .chain(["--export-3mf", "out.3mf"])
        .chain(files.iter().map(|(name, _)| *name))
        .collect();
    let base = root.join(case);
    let (native, native_dir) = export(&base, "native", runner.bin(), &argv, files);
    assert!(
        native.status.success(),
        "Native {case}: {}",
        String::from_utf8_lossy(&native.stderr)
    );
    let expected = archive_members(&native_dir.join("out.3mf"));
    let (ares, ares_dir) = export(
        &base,
        "ares",
        Path::new(env!("CARGO_BIN_EXE_ares")),
        &argv,
        files,
    );
    assert!(
        ares.status.success(),
        "Ares {case}: {}",
        String::from_utf8_lossy(&ares.stderr)
    );
    compare_archive_members(
        &expected,
        &archive_members(&ares_dir.join("out.3mf")),
        &ares_dir.join("out.3mf"),
    );
    assert_eq!(
        result_comparison_bytes(&fs::read(ares_dir.join("result.json")).unwrap()),
        result_comparison_bytes(&fs::read(native_dir.join("result.json")).unwrap()),
        "result.json differs for {case}"
    );
}
pub(super) fn matches_native_fixture(
    root: &Path,
    case: &str,
    args: &[&str],
    files: &[(&str, &[u8])],
    fixture: &str,
) {
    let argv: Vec<&str> = args
        .iter()
        .copied()
        .chain(["--export-3mf", "out.3mf"])
        .chain(files.iter().map(|(name, _)| *name))
        .collect();
    let base = root.join(case);
    let (ares, ares_dir) = export(
        &base,
        "ares",
        Path::new(env!("CARGO_BIN_EXE_ares")),
        &argv,
        files,
    );
    assert!(
        ares.status.success(),
        "Ares {case}: {}",
        String::from_utf8_lossy(&ares.stderr)
    );
    let fixtures = repo_root().join("tests/parity/export-3mf-multi-native");
    compare_archive_members(
        &archive_members(&fixtures.join(format!("{fixture}.3mf"))),
        &archive_members(&ares_dir.join("out.3mf")),
        &ares_dir.join("out.3mf"),
    );
    assert_eq!(
        result_comparison_bytes(&fs::read(ares_dir.join("result.json")).unwrap()),
        result_comparison_bytes(
            &fs::read(fixtures.join(format!("{fixture}.result.json"))).unwrap()
        ),
        "result.json differs for {case}"
    );
}
