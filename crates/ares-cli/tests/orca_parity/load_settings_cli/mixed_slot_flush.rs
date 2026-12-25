//! Native parity for mixed-slot row and column zeroing during CLI flush-matrix
//! reconstruction (`OrcaSlicer.cpp:3982-4021`).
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

const J1_FIXTURE: &str = "brim-collision-volumes/j1-per-extruder.3mf";

#[test]
fn saved_mixed_slot_zeros_flush_row_and_column_across_routes() {
    let Some(_) = native_environment::binary("ARES_ORCA_BIN") else {
        return;
    };
    let root = artifact_root("mixed-slot-flush-saved-");
    let project = build_three_slot_j1(&root, "saved-mixed.3mf", true, false);
    compare_settings(
        &subdir(&root, "export-settings"),
        &["--export-settings", "out/s.json", "--outputdir", "out"],
        &project,
    );
    compare_slice(
        &subdir(&root, "slice"),
        &["--slice", "0", "--outputdir", "out"],
        &project,
    );
    compare_exported_3mf_settings(
        &subdir(&root, "export-3mf"),
        &["--export-3mf", "out.3mf", "--outputdir", "out"],
        &project,
    );
}

#[test]
fn cli_filament_is_mixed_override_precedence_matches_native() {
    let Some(_) = native_environment::binary("ARES_ORCA_BIN") else {
        return;
    };
    let root = artifact_root("mixed-slot-flush-cli-override-");
    let unmixed = build_three_slot_j1(&root, "unmixed.3mf", false, false);
    compare_slice(
        &subdir(&root, "cli-on-slice"),
        &[
            "--filament-is-mixed=0,0,1",
            "--filament-mixed-components=;;1,2",
            "--filament-mixed-sublayer-ratios=;;1,1",
            "--slice",
            "0",
            "--outputdir",
            "out",
        ],
        &unmixed,
    );
    compare_settings(
        &subdir(&root, "cli-on-settings"),
        &[
            "--filament-is-mixed=0,0,1",
            "--filament-mixed-components=;;1,2",
            "--filament-mixed-sublayer-ratios=;;1,1",
            "--export-settings",
            "out/s.json",
            "--outputdir",
            "out",
        ],
        &unmixed,
    );

    let saved_mixed = build_three_slot_j1(&root, "saved-mixed.3mf", true, false);
    compare_slice(
        &subdir(&root, "cli-off-slice"),
        &[
            "--filament-is-mixed=0,0,0",
            "--filament-mixed-components=;;",
            "--slice",
            "0",
            "--outputdir",
            "out",
        ],
        &saved_mixed,
    );
}

#[test]
fn support_filaments_still_zero_mixed_slot_entries() {
    let Some(_) = native_environment::binary("ARES_ORCA_BIN") else {
        return;
    };
    let root = artifact_root("mixed-slot-flush-support-");
    let project = build_three_slot_j1(&root, "support-mixed.3mf", true, true);
    compare_settings(
        &subdir(&root, "export-settings"),
        &["--export-settings", "out/s.json", "--outputdir", "out"],
        &project,
    );
}

fn subdir(root: &Path, name: &str) -> PathBuf {
    let dir = root.join(name);
    fs::create_dir_all(&dir).unwrap();
    dir
}

fn build_three_slot_j1(root: &Path, name: &str, mixed_third: bool, all_support: bool) -> PathBuf {
    let source = repo().join("tests/parity").join(J1_FIXTURE);
    rewrite_project_settings(root, name, &source, |settings| {
        settings.insert(
            "filament_settings_id".to_owned(),
            json!(["Snapmaker J1 PLA", "Snapmaker J1 PLA", "Snapmaker J1 PLA"]),
        );
        settings.insert(
            "filament_colour".to_owned(),
            json!(["#CF3020", "#307CC0", "#00AA00"]),
        );
        settings.insert(
            "filament_is_mixed".to_owned(),
            json!(if mixed_third {
                ["0", "0", "1"]
            } else {
                ["0", "0", "0"]
            }),
        );
        settings.insert(
            "filament_mixed_components".to_owned(),
            json!(if mixed_third {
                ["", "", "1,2"]
            } else {
                ["", "", ""]
            }),
        );
        settings.insert(
            "filament_is_support".to_owned(),
            json!(if all_support {
                ["1", "1", "1"]
            } else {
                ["0", "0", "0"]
            }),
        );
        settings.insert(
            "filament_diameter".to_owned(),
            json!(["1.75", "1.75", "1.75"]),
        );
        settings.insert(
            "filament_flow_ratio".to_owned(),
            json!(["0.98", "0.98", "0.98"]),
        );
        settings.insert("filament_type".to_owned(), json!(["PLA", "PLA", "PLA"]));
        settings.insert(
            "filament_vendor".to_owned(),
            json!(["Generic", "Generic", "Generic"]),
        );
        settings.insert(
            "filament_ids".to_owned(),
            json!(["OFSa39yP", "OFSa39yP", ""]),
        );
        settings.insert("filament_nozzle_map".to_owned(), json!(["0", "1", "0"]));
        settings.insert("filament_volume_map".to_owned(), json!(["0", "0", "0"]));
        settings.insert("enable_mixed_color_sublayer".to_owned(), json!("1"));
        settings.remove("flush_volumes_matrix");
    })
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

fn compare_exported_3mf_settings(root: &Path, argv: &[&str], input: &Path) {
    let args: Vec<String> = argv.iter().map(|arg| (*arg).to_owned()).collect();
    let native = run(root, "native", &args, input);
    let ares = run(root, "ares", &args, input);
    assert_eq!(native.0, Some(0), "native failed: {root:?}");
    compare_output(root, &native, &ares, &[]);
    let native_json = root.join("native-project-settings.json");
    let ares_json = root.join("ares-project-settings.json");
    fs::write(
        &native_json,
        read_3mf_settings(&native.3.join("out/out.3mf")),
    )
    .unwrap();
    fs::write(&ares_json, read_3mf_settings(&ares.3.join("out/out.3mf"))).unwrap();
    compare_settings_json(root, &native_json, &ares_json);
}

fn read_3mf_settings(path: &Path) -> Vec<u8> {
    let mut archive = ZipArchive::new(Cursor::new(fs::read(path).unwrap())).unwrap();
    let mut member = archive.by_name("Metadata/project_settings.config").unwrap();
    let mut data = Vec::new();
    member.read_to_end(&mut data).unwrap();
    data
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
