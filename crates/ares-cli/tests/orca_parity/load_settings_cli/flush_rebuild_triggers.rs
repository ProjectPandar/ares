//! Native parity for CLI flush-matrix rebuild triggers on nozzle-count switches
//! and non-BBL multi-nozzle 3MFs (`OrcaSlicer.cpp:1544,1759,1824-1838,3337,3441,3866`).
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

const TWO_CATEGORIES: &str = "bbl-type1-tower/two-categories.3mf";
const J1_TWO_NOZZLE: &str = "brim-collision-volumes/j1-per-extruder.3mf";

#[test]
fn nozzle_switch_rebuilds_flush_matrix_despite_short_volume_type() {
    let Some(_) = native_environment::binary("ARES_ORCA_BIN") else {
        return;
    };
    let root = artifact_root("flush-rebuild-nozzle-switch-");
    let source = repo().join("tests/parity").join(TWO_CATEGORIES);
    let h2d_mp = format!(
        "{};{}",
        profile("BBL/machine/Bambu Lab H2D 0.4 nozzle.json"),
        profile("BBL/process/0.20mm Standard @BBL H2D.json"),
    );
    let h2c_mp = format!(
        "{};{}",
        profile("BBL/machine/Bambu Lab H2C 0.4 nozzle.json"),
        profile("BBL/process/0.20mm Standard @BBL H2C.json"),
    );

    compare_settings(
        &subdir(&root, "h2d-mp-settings"),
        &[
            "--load-settings",
            &h2d_mp,
            "--export-settings",
            "out/s.json",
            "--outputdir",
            "out",
        ],
        &source,
    );
    compare_slice(
        &subdir(&root, "h2d-mp-slice"),
        &[
            "--load-settings",
            &h2d_mp,
            "--slice",
            "0",
            "--outputdir",
            "out",
        ],
        &source,
    );
    compare_settings(
        &subdir(&root, "h2c-mp-settings"),
        &[
            "--load-settings",
            &h2c_mp,
            "--export-settings",
            "out/s.json",
            "--outputdir",
            "out",
        ],
        &source,
    );
}

#[test]
fn non_bbl_multi_nozzle_rebuilds_flush_matrix_across_routes() {
    let Some(_) = native_environment::binary("ARES_ORCA_BIN") else {
        return;
    };
    let root = artifact_root("flush-rebuild-non-bbl-");
    let source = repo().join("tests/parity").join(J1_TWO_NOZZLE);
    let stale = json!(["0", "777", "888", "0", "0", "777", "888", "0"]);
    let non_bbl = build_stale_matrix(&root, "nonbbl-two-nozzle.3mf", (&source, true), &stale);
    let h2c_mp = format!(
        "{};{}",
        profile("BBL/machine/Bambu Lab H2C 0.4 nozzle.json"),
        profile("BBL/process/0.20mm Standard @BBL H2C.json"),
    );
    let h2d_fil = profile("BBL/filament/Bambu PLA Basic @BBL H2D.json");
    let h2d_pair = format!("{h2d_fil};{h2d_fil}");

    compare_settings(
        &subdir(&root, "nonbbl-plain-settings"),
        &["--export-settings", "out/s.json", "--outputdir", "out"],
        &non_bbl,
    );
    compare_slice(
        &subdir(&root, "nonbbl-plain-slice"),
        &["--slice", "0", "--outputdir", "out"],
        &non_bbl,
    );
    compare_settings(
        &subdir(&root, "nonbbl-h2c-settings"),
        &[
            "--load-settings",
            &h2c_mp,
            "--export-settings",
            "out/s.json",
            "--outputdir",
            "out",
        ],
        &non_bbl,
    );
    compare_settings(
        &subdir(&root, "nonbbl-fil-settings"),
        &[
            "--load-filaments",
            &h2d_pair,
            "--export-settings",
            "out/s.json",
            "--outputdir",
            "out",
        ],
        &non_bbl,
    );

    // Control: matching BBL multi-nozzle archive preserves its stored matrix.
    let bbl = build_stale_matrix(&root, "bbl-two-nozzle.3mf", (&source, false), &stale);
    compare_settings(
        &subdir(&root, "bbl-control-settings"),
        &["--export-settings", "out/s.json", "--outputdir", "out"],
        &bbl,
    );
}

#[test]
fn h2d_left_high_flow_cli_rebuild_uses_raw_nozzle_volume() {
    let Some(_) = native_environment::binary("ARES_ORCA_BIN") else {
        return;
    };
    let root = artifact_root("flush-rebuild-left-high-flow-");
    let source = repo().join("tests/parity/master-extruder-id/stock-right-only.3mf");
    let project = rewrite_archive(&root, "left-high-flow.3mf", (&source, false), |settings| {
        settings.insert("master_extruder_id".to_owned(), json!("2"));
    });
    let machine_process = format!(
        "{};{}",
        profile("BBL/machine/Bambu Lab H2D 0.4 nozzle.json"),
        profile("BBL/process/0.20mm Standard @BBL H2D.json"),
    );
    let filaments = format!(
        "{};{}",
        profile("BBL/filament/Generic TPU @BBL H2D.json"),
        profile("BBL/filament/Bambu PLA Basic @BBL H2D.json"),
    );
    compare_slice(
        &subdir(&root, "left-high-flow-slice"),
        &[
            "--load-settings",
            &machine_process,
            "--load-filaments",
            &filaments,
            "--nozzle-volume-type",
            "High Flow,Standard",
            "--slice",
            "1",
            "--outputdir",
            "out",
        ],
        &project,
    );
    compare_settings(
        &subdir(&root, "left-high-flow-settings"),
        &[
            "--load-settings",
            &machine_process,
            "--load-filaments",
            &filaments,
            "--nozzle-volume-type",
            "High Flow,Standard",
            "--export-settings",
            "out/s.json",
            "--outputdir",
            "out",
        ],
        &project,
    );
}

fn subdir(root: &Path, name: &str) -> PathBuf {
    let dir = root.join(name);
    fs::create_dir_all(&dir).unwrap();
    dir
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

fn build_stale_matrix(
    root: &Path,
    name: &str,
    (source, strip_bbl): (&Path, bool),
    stale_matrix: &Value,
) -> PathBuf {
    rewrite_archive(root, name, (source, strip_bbl), |settings| {
        settings.insert("flush_volumes_matrix".to_owned(), stale_matrix.clone());
    })
}

fn rewrite_archive(
    root: &Path,
    name: &str,
    (source, strip_bbl): (&Path, bool),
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
        if strip_bbl && member_name == "3D/3dmodel.model" {
            let xml = String::from_utf8(data)
                .unwrap()
                .replace("BambuStudio", "OtherApp")
                .replace("OrcaSlicer", "OtherApp");
            data = xml.into_bytes();
        } else if member_name == "Metadata/project_settings.config" {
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
