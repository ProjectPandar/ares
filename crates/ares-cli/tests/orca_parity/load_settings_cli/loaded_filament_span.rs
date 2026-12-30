//! Native parity for CLI `filament_count` binding (`OrcaSlicer.cpp:1893,2528-2529,3855-3863`),
//! loaded overlay span (`OrcaSlicer.cpp:3593-3622`), and multi-action ARD-0123 refusals.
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
const CANTILEVER: &str = "ordered-slicing-warnings/cantilever-with-gap.3mf";
const ARD_0123_ERR: &str = "Error: loaded filament selection has 2 slots but the project embeds 1; load at most 1 files or add the filament to the project first\n";
const ARD_0123_TRIPLE_ERR: &str = "Error: loaded filament selection has 3 slots but the project embeds 1; load at most 1 files or add the filament to the project first\n";

#[test]
fn non_bbl_loaded_filament_count_bounds_palette_growth() {
    let Some(_) = native_environment::binary("ARES_ORCA_BIN") else {
        return;
    };
    let root = artifact_root("loaded-filament-count-non-bbl-");
    let source = repo().join("tests/parity").join(TWO_CATEGORIES);
    let x1_fil = profile("BBL/filament/Bambu PLA Basic @BBL X1C.json");

    let valid = rewrite_archive(&root, "nonbbl-two-to-one-valid.3mf", (&source, true), |s| {
        s.insert("filament_colour".to_owned(), json!(["#F2754E"]));
        s.insert("filament_is_support".to_owned(), json!(["0"]));
        s.remove("flush_volumes_matrix");
    });
    compare_settings(
        &subdir(&root, "valid"),
        &[
            "--load-filaments",
            &x1_fil,
            "--export-settings",
            "out/s.json",
            "--outputdir",
            "out",
        ],
        &valid,
    );

    let mismatch = rewrite_archive(
        &root,
        "nonbbl-two-to-one-mismatch.3mf",
        (&source, true),
        |s| {
            s.insert("filament_colour".to_owned(), json!(["#F2754E"]));
            s.remove("flush_volumes_matrix");
        },
    );
    let dir = subdir(&root, "mismatch");
    let args = vec![
        "--load-filaments".to_owned(),
        x1_fil,
        "--export-settings".to_owned(),
        "out/s.json".to_owned(),
        "--outputdir".to_owned(),
        "out".to_owned(),
    ];
    let native = run(&dir, "native", &args, &mismatch);
    let ares = run(&dir, "ares", &args, &mismatch);
    assert_eq!(native.0, Some(251), "native mismatch exit");
    assert_eq!(ares.0, native.0, "ares mismatch exit");
}

#[test]
fn empty_embedded_filament_names_keep_loaded_span() {
    let Some(_) = native_environment::binary("ARES_ORCA_BIN") else {
        return;
    };
    let root = artifact_root("loaded-filament-span-");
    let source = repo().join("tests/parity").join(CANTILEVER);
    let pair = format!(
        "{};{}",
        profile("BBL/filament/Bambu PLA Basic @BBL X1C.json"),
        profile("BBL/filament/Bambu PLA Basic @BBL H2D.json"),
    );
    let empty_names = rewrite_archive(&root, "empty-names.3mf", (&source, false), |s| {
        s.insert("filament_settings_id".to_owned(), json!([]));
        s.insert("filament_ids".to_owned(), json!(["OLD_ID"]));
    });
    compare_settings(
        &subdir(&root, "dense"),
        &[
            "--load-filaments",
            &pair,
            "--export-settings",
            "out/s.json",
            "--outputdir",
            "out",
        ],
        &empty_names,
    );
}

#[test]
fn selection_above_embedded_filaments_refused_across_actions() {
    let root = artifact_root("filaments-above-project-actions-");
    let cant = repo().join("tests/parity").join(CANTILEVER);
    let x1_mp = format!(
        "{};{}",
        profile("BBL/machine/Bambu Lab X1 Carbon 0.4 nozzle.json"),
        profile("BBL/process/0.20mm Standard @BBL X1C.json"),
    );
    let x1_fil = profile("BBL/filament/Bambu PLA Basic @BBL X1C.json");
    let triple = format!("{x1_fil};{x1_fil};{x1_fil}");
    let sparse = format!("{x1_fil};;{x1_fil}");

    for (label, base_args) in [
        ("set", vec!["--export-settings", "s.json"]),
        ("e3", vec!["--export-3mf", "x.3mf"]),
        ("slice", vec!["--slice", "1", "--outputdir", "out"]),
        (
            "sl3",
            vec![
                "--slice",
                "1",
                "--outputdir",
                "out",
                "--export-3mf",
                "x.3mf",
            ],
        ),
        ("upset", vec!["--uptodate", "--export-settings", "s.json"]),
        ("upe3", vec!["--uptodate", "--export-3mf", "x.3mf"]),
        (
            "up",
            vec!["--uptodate", "--slice", "1", "--outputdir", "out"],
        ),
    ] {
        let mut args: Vec<String> = base_args.into_iter().map(str::to_owned).collect();
        args.extend([
            "--load-settings".to_owned(),
            x1_mp.clone(),
            "--load-filaments".to_owned(),
            triple.clone(),
        ]);
        let dir = subdir(&root, label);
        let result = run(&dir, "ares", &args, &cant);
        assert_eq!(result.0, Some(1), "refusal exit {label}");
        assert!(result.1.is_empty(), "refusal stdout {label}");
        assert_eq!(
            String::from_utf8(result.2).unwrap(),
            ARD_0123_TRIPLE_ERR,
            "refusal stderr {label}"
        );
    }

    let sparse_args = vec![
        "--export-settings".to_owned(),
        "s.json".to_owned(),
        "--load-filaments".to_owned(),
        sparse,
    ];
    let result = run(&subdir(&root, "sparse"), "ares", &sparse_args, &cant);
    assert_eq!(result.0, Some(1), "sparse refusal exit");
    assert_eq!(
        String::from_utf8(result.2).unwrap(),
        ARD_0123_TRIPLE_ERR,
        "sparse refusal stderr"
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
