//! `GCode.cpp:8458-8485` + `GCodeWriter.cpp:1156-1173,1279-1295`: a
//! spiral-vase `change_layer` calls `travel_to_z`, which emits nothing when
//! the live writer Z already equals the target layer Z. The input project is
//! rewritten in memory and re-exported by Native (`--export-3mf`), so the
//! sliced archive is Native-resaved.

use std::{
    fs,
    io::{Cursor, Read, Write},
};

use serde_json::{Value, json};

use super::{compare_slice, temp_root};
use crate::runner::{OrcaRunner, repo_root, stages};

fn apply_edits(config: &mut Value, edits: &[(&str, Value)]) {
    let map = config.as_object_mut().unwrap();
    for (key, value) in edits {
        map.insert((*key).to_owned(), value.clone());
    }
}

fn rewrite_settings(source: &[u8], edits: &[(&str, Value)]) -> Vec<u8> {
    let mut archive = zip::ZipArchive::new(Cursor::new(source)).unwrap();
    let mut out = Cursor::new(Vec::new());
    {
        let mut writer = zip::ZipWriter::new(&mut out);
        for index in 0..archive.len() {
            let mut file = archive.by_index(index).unwrap();
            let name = file.name().to_owned();
            let compression = file.compression();
            let mut data = Vec::new();
            file.read_to_end(&mut data).unwrap();
            if name == "Metadata/project_settings.config" {
                let mut config: Value = serde_json::from_slice(&data).unwrap();
                apply_edits(&mut config, edits);
                data = serde_json::to_vec_pretty(&config).unwrap();
            }
            writer
                .start_file(
                    name,
                    zip::write::SimpleFileOptions::default().compression_method(compression),
                )
                .unwrap();
            writer.write_all(&data).unwrap();
        }
        writer.finish().unwrap();
    }
    out.into_inner()
}

fn native_resave(
    runner: &OrcaRunner,
    root: &std::path::Path,
    source: &[u8],
    edits: &[(&str, Value)],
) -> Vec<u8> {
    let pre = root.join("pre.3mf");
    let saved = root.join("saved.3mf");
    fs::write(&pre, rewrite_settings(source, edits)).unwrap();
    stages::run(
        runner.bin(),
        [
            "--export-3mf".to_owned(),
            saved.to_str().unwrap().to_owned(),
            pre.to_str().unwrap().to_owned(),
        ],
        stages::Stage::Export,
        root,
    )
    .unwrap();
    fs::read(saved).unwrap()
}

#[test]
fn x2d_short_load_time_spiral_change_layer_suppresses_redundant_z_matches_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = temp_root("spiral-change-layer-z-x2d-");
    let source =
        fs::read(repo_root().join(
            "tests/parity/filament-group-flush-context/x2d_pla_short_middle_high_load_time.3mf",
        ))
        .unwrap();
    let saved = native_resave(
        &runner,
        &root,
        &source,
        &[
            ("spiral_mode", json!("1")),
            ("print_sequence", json!("by object")),
        ],
    );
    let input = root.join("input.3mf");
    fs::write(&input, saved).unwrap();
    let argv = [
        "--debug".into(),
        "0".into(),
        "--slice".into(),
        "0".into(),
        "--outputdir".into(),
        "out".into(),
        input.into_os_string(),
    ];
    compare_slice(&runner, &root, &argv);
}
