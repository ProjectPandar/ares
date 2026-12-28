//! Native parity for flush matrices of printers with a nozzle that no printer
//! variant matches (`OrcaSlicer.cpp:3951-3979`, `PrintConfig.cpp:10830-10884`,
//! ARD-0129).
#![cfg(target_os = "linux")]

use std::{
    fs,
    io::{Cursor, Read, Write},
    path::{Path, PathBuf},
};

use serde_json::{Map, Value, json};
use zip::{ZipArchive, ZipWriter, write::SimpleFileOptions};

use super::project_preset_support::{
    artifact_root, compare_output, compare_settings_json, native_environment, repo, run,
};

#[test]
fn idex_primary_generated_matches_native_across_routes() {
    let Some(_) = native_environment::binary("ARES_ORCA_BIN") else {
        return;
    };
    let root = artifact_root("unmatched-variant-idex-primary-");
    let input = fixture("imex-plate-routing/idex-primary-generated.3mf");
    let presets = format!(
        "{};{}",
        profile("Vivedino/machine/Xplorer IDEX 0.4 nozzle.json"),
        profile("Vivedino/process/0.20mm Standard @Xplorer 0.4.json"),
    );
    compare_slice(&root, &["--slice", "0", "--outputdir", "out"], &input);
    compare_slice(
        &root,
        &["--uptodate", "--slice", "0", "--outputdir", "out"],
        &input,
    );
    compare_settings(
        &root,
        &[
            "--uptodate",
            "--export-settings",
            "out/s.json",
            "--outputdir",
            "out",
        ],
        &input,
    );
    compare_slice(
        &root,
        &[
            "--load-settings",
            &presets,
            "--slice",
            "0",
            "--outputdir",
            "out",
        ],
        &input,
    );
}

#[test]
fn idex_two_colours_matches_native_on_export_and_slice() {
    let Some(_) = native_environment::binary("ARES_ORCA_BIN") else {
        return;
    };
    let root = artifact_root("unmatched-variant-idex-two-colours-");
    let input = fixture("imex-plate-routing/idex-two-colours.3mf");
    compare_settings(
        &root,
        &["--export-settings", "out/s.json", "--outputdir", "out"],
        &input,
    );
    compare_slice(&root, &["--slice", "0", "--outputdir", "out"], &input);
}

#[test]
fn snapmaker_j1_unmatched_second_nozzle_matches_native() {
    let Some(_) = native_environment::binary("ARES_ORCA_BIN") else {
        return;
    };
    let root = artifact_root("unmatched-variant-snapmaker-j1-");
    let short = json!(["0", "247", "529", "0"]);
    for (label, source, matrix) in [
        ("two-tools", "no-move-z-lift/by-layer-two-tools.3mf", None),
        (
            "head-count",
            "timelapse-photo-head-count/left-tall-off-empty.3mf",
            None,
        ),
        (
            "short",
            "zero-area-orientation/fuzzy-none-control.3mf",
            Some(short),
        ),
    ] {
        let project = rewrite_project_settings(
            &root,
            &format!("{label}.3mf"),
            &fixture(source),
            |settings| {
                settings.remove("flush_volumes_matrix");
                if let Some(value) = &matrix {
                    settings.insert("flush_volumes_matrix".to_owned(), value.clone());
                }
            },
        );
        compare_settings(
            &root,
            &["--export-settings", "out/s.json", "--outputdir", "out"],
            &project,
        );
    }
}

fn fixture(rel: &str) -> PathBuf {
    repo().join("tests/parity").join(rel)
}

fn profile(rel: &str) -> String {
    repo()
        .join("target/resources/profiles")
        .join(rel)
        .display()
        .to_string()
}

fn compare_slice(root: &Path, argv: &[&str], input: &Path) {
    let args: Vec<String> = argv.iter().map(|arg| (*arg).to_owned()).collect();
    let native = run(root, "native", &args, input);
    let ares = run(root, "ares", &args, input);
    assert_eq!(native.0, Some(0), "native failed: {root:?}");
    compare_output(root, &native, &ares, &["out/plate_1.gcode"]);
}

fn compare_settings(root: &Path, argv: &[&str], input: &Path) {
    let args: Vec<String> = argv.iter().map(|arg| (*arg).to_owned()).collect();
    let native = run(root, "native", &args, input);
    let ares = run(root, "ares", &args, input);
    assert_eq!(native.0, Some(0), "native failed: {root:?}");
    compare_output(root, &native, &ares, &[]);
    compare_settings_json(
        root,
        &native.3.join("out/s.json"),
        &ares.3.join("out/s.json"),
    );
}

fn rewrite_project_settings(
    root: &Path,
    name: &str,
    source: &Path,
    edit: impl FnOnce(&mut Map<String, Value>),
) -> PathBuf {
    let out = root.join(name);
    let mut archive = ZipArchive::new(Cursor::new(fs::read(source).unwrap())).unwrap();
    let mut writer = ZipWriter::new(fs::File::create(&out).unwrap());
    let mut edit = Some(edit);
    for index in 0..archive.len() {
        let mut member = archive.by_index(index).unwrap();
        let member_name = member.name().to_owned();
        let mut data = Vec::new();
        member.read_to_end(&mut data).unwrap();
        if member_name == "Metadata/project_settings.config" {
            let mut config: Value = serde_json::from_slice(&data).unwrap();
            edit.take().unwrap()(config.as_object_mut().unwrap());
            data = serde_json::to_vec_pretty(&config).unwrap();
        }
        writer
            .start_file(member_name, SimpleFileOptions::default())
            .unwrap();
        writer.write_all(&data).unwrap();
    }
    writer.finish().unwrap();
    out
}
