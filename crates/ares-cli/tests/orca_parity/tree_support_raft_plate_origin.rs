//! `TreeSupport.cpp:679-701`, `TreeSupport3D.cpp:3675-3677`: organic tree
//! support bed clipping uses the selected plate origin on every plate.

use std::{
    fs,
    io::{Cursor, Read, Write},
    path::Path,
    process::Command,
};

use serde_json::{Map, Value, json};
use zip::{ZipArchive, ZipWriter, write::SimpleFileOptions};

use crate::{OrcaRunner, artifacts, golden, runner::stages};

const TWO_OBJECTS: &[u8] =
    include_bytes!("../../../../tests/parity/saved-many-plates/two-objects.3mf");

fn patch_settings(source: &[u8], changes: &[(&str, &str)]) -> Vec<u8> {
    let mut reader = ZipArchive::new(Cursor::new(source)).unwrap();
    let mut writer = ZipWriter::new(Cursor::new(Vec::new()));
    for index in 0..reader.len() {
        let mut entry = reader.by_index(index).unwrap();
        let name = entry.name().to_owned();
        let mut bytes = Vec::new();
        entry.read_to_end(&mut bytes).unwrap();
        if name == "Metadata/project_settings.config" {
            let mut config: Map<String, Value> = serde_json::from_slice(&bytes).unwrap();
            for &(key, value) in changes {
                config.insert(key.to_owned(), json!(value));
            }
            bytes = serde_json::to_vec(&config).unwrap();
        }
        writer
            .start_file(name, SimpleFileOptions::default())
            .unwrap();
        writer.write_all(&bytes).unwrap();
    }
    writer.finish().unwrap().into_inner()
}

fn compare_all_plates(label: &str, project: &[u8]) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = tempfile::Builder::new()
        .prefix(&format!("organic-tree-raft-{label}-"))
        .tempdir_in(artifacts::root_from_env().unwrap())
        .unwrap()
        .keep();
    let input = root.join("input.3mf");
    fs::write(&input, project).unwrap();
    let native_work = root.join("native");
    fs::create_dir_all(native_work.join("out")).unwrap();
    let args = vec![
        "--debug".to_owned(),
        "0".to_owned(),
        "--slice".to_owned(),
        "0".to_owned(),
        "--outputdir".to_owned(),
        "out".to_owned(),
        input.to_str().unwrap().to_owned(),
    ];
    stages::run_live(
        runner.bin(),
        args.clone(),
        stages::Stage::Slice,
        &native_work,
    )
    .unwrap();
    let ares_work = root.join("ares");
    fs::create_dir_all(ares_work.join("out")).unwrap();
    let ares = Command::new(env!("CARGO_BIN_EXE_ares"))
        .current_dir(&ares_work)
        .args(&args)
        .output()
        .unwrap();
    assert!(
        ares.status.success(),
        "{label} at {root:?}: {}",
        String::from_utf8_lossy(&ares.stderr)
    );
    for plate in ["plate_1.gcode", "plate_2.gcode"] {
        let native = fs::read(native_work.join("out").join(plate)).unwrap();
        let actual = fs::read(ares_work.join("out").join(plate)).unwrap();
        golden::compare_ordered_bytes_generator_only(&native, &actual)
            .unwrap_or_else(|error| panic!("{label} {plate} at {root:?}: {error}"));
    }
    assert!(Path::new(&native_work.join("out/plate_2.gcode")).is_file());
}

#[test]
fn organic_tree_raft_matches_native_on_both_plates() {
    for (label, raft, support) in [
        ("raft1", "1", "0"),
        ("raft2", "2", "0"),
        ("raft3", "3", "0"),
        ("raft4", "4", "0"),
        ("raft2-support", "2", "1"),
        ("raft3-support", "3", "1"),
        ("raft4-support", "4", "1"),
    ] {
        let project = patch_settings(
            TWO_OBJECTS,
            &[("raft_layers", raft), ("enable_support", support)],
        );
        compare_all_plates(label, &project);
    }
}
