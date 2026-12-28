#![cfg(target_os = "linux")]

use std::{
    fs,
    io::{Cursor, Read, Write},
    process::Command,
};

use serde_json::{Value, json};

const R1: &[u8] = include_bytes!("../../../../../tests/parity/semm-ramming/R1.3mf");

#[test]
fn toolchange_flushes_prime_tower_volume_to_the_outgoing_filament() {
    let input = without_ramming();
    let (root, native_stats, ares_stats) = run_pair("toolchange-tower-cache", &input);
    let native = &native_stats["summary"]["filaments"];
    assert_eq!(
        native[0]["prime_tower"]["volume"],
        json!(4005.149),
        "{root:?}"
    );
    assert_eq!(
        native[1]["prime_tower"]["volume"],
        json!(1944.728),
        "{root:?}"
    );
    for index in 0..2 {
        assert_eq!(
            ares_stats["summary"]["filaments"][index]["prime_tower"], native[index]["prime_tower"],
            "prime tower filament {index}: {root:?}"
        );
    }
}

fn without_ramming() -> Vec<u8> {
    let mut input = zip::ZipArchive::new(Cursor::new(R1)).unwrap();
    let mut output = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for index in 0..input.len() {
        let mut member = input.by_index(index).unwrap();
        let mut bytes = Vec::new();
        member.read_to_end(&mut bytes).unwrap();
        if member.name() == "Metadata/project_settings.config" {
            let mut config: Value = serde_json::from_slice(&bytes).unwrap();
            config["enable_filament_ramming"] = json!("0");
            bytes = serde_json::to_vec(&config).unwrap();
        }
        output
            .start_file(
                member.name(),
                zip::write::SimpleFileOptions::default().compression_method(member.compression()),
            )
            .unwrap();
        output.write_all(&bytes).unwrap();
    }
    output.finish().unwrap().into_inner()
}

fn run_pair(label: &str, input: &[u8]) -> (std::path::PathBuf, Value, Value) {
    let Some(runner) = crate::runner::OrcaRunner::from_env().unwrap() else {
        panic!("official v2.5.5 reference required");
    };
    let root = tempfile::Builder::new()
        .prefix(label)
        .tempdir_in(crate::artifacts::root_from_env().unwrap())
        .unwrap()
        .keep();
    let project = root.join("input.3mf");
    fs::write(&project, input).unwrap();
    let native_dir = root.join("native/out");
    let ares_dir = root.join("ares/out");
    fs::create_dir_all(&native_dir).unwrap();
    fs::create_dir_all(&ares_dir).unwrap();
    let native = Command::new(runner.bin())
        .args(
            crate::runner::application::native_arguments(vec![
                "--slice".to_owned(),
                "0".to_owned(),
                "--export-statistics".to_owned(),
                "--outputdir".to_owned(),
                native_dir.display().to_string(),
                project.display().to_string(),
            ])
            .unwrap(),
        )
        .current_dir(&root)
        .output()
        .unwrap();
    assert_eq!(native.status.code(), Some(0), "{root:?}: {native:?}");
    let mut cli = Command::new(env!("CARGO_BIN_EXE_ares"));
    cli.args(["--slice", "0", "--export-statistics", "--outputdir"])
        .arg(&ares_dir)
        .arg(&project);
    if let Some(supply) = crate::runner::application::project_supply().unwrap() {
        cli.arg("--project-preset-catalog")
            .arg(&supply.catalog_path);
    }
    let ares = cli.current_dir(&root).output().unwrap();
    assert_eq!(
        ares.status.code(),
        native.status.code(),
        "{root:?}: {ares:?}"
    );
    assert_eq!(ares.stdout, native.stdout, "{root:?}");
    assert_eq!(ares.stderr, native.stderr, "{root:?}");
    let native_stats: Value =
        serde_json::from_slice(&fs::read(native_dir.join("plate_1.statistics.json")).unwrap())
            .unwrap();
    let ares_stats: Value =
        serde_json::from_slice(&fs::read(ares_dir.join("plate_1.statistics.json")).unwrap())
            .unwrap();
    (root, native_stats, ares_stats)
}
