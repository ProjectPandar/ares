//! `GCode.cpp:10838-10896,11062,11348` + `GCodeWriter.cpp:901-932,936-980`:
//! a spiral-vase print performs the toolchange lazy lift immediately
//! (`m_spiral_vase != nullptr`), then the custom change-filament retract
//! eagerly lifts again from the raised writer Z. The input projects are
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

fn run_case(label: &str, relative: &str, edits: &[(&str, Value)]) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = temp_root(&format!("spiral-double-lift-{label}-"));
    let source = fs::read(repo_root().join(relative)).unwrap();
    let saved = native_resave(&runner, &root, &source, edits);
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

fn spiral_by_object() -> Vec<(&'static str, Value)> {
    vec![
        ("spiral_mode", json!("1")),
        ("print_sequence", json!("by object")),
    ]
}

#[test]
fn seamgap_spiral_by_object_double_lift_matches_native() {
    run_case(
        "seamgap-auto",
        "tests/parity/saved-seam-painted/seamgap.3mf",
        &spiral_by_object(),
    );
}

#[test]
fn seamgap_spiral_by_object_spiral_hop_double_lift_matches_native() {
    let mut edits = spiral_by_object();
    edits.push(("z_hop_types", json!(["Spiral Lift", "Spiral Lift"])));
    run_case(
        "seamgap-spiral-hop",
        "tests/parity/saved-seam-painted/seamgap.3mf",
        &edits,
    );
}

#[test]
fn exclude_outline_jitter_spiral_by_layer_double_lift_matches_native() {
    run_case(
        "exclude-outline-jitter",
        "tests/parity/validation/exclude-outline-jitter.3mf",
        &[
            ("spiral_mode", json!("1")),
            ("print_sequence", json!("by layer")),
        ],
    );
}

#[test]
fn belt_independent_heads_spiral_by_object_double_lift_matches_native() {
    run_case(
        "belt-independent-heads",
        "tests/parity/belt-placement/independent-heads-standard.3mf",
        &spiral_by_object(),
    );
}

#[test]
fn role_legacy_spiral_by_object_double_lift_matches_native() {
    run_case(
        "role-legacy",
        "tests/parity/role-wrapping-template-filament/role-legacy.3mf",
        &spiral_by_object(),
    );
}

#[test]
fn x2d_no_tower_spiral_by_object_double_lift_matches_native() {
    run_case(
        "x2d-no-tower",
        "tests/parity/no-tower-timelapse-gate/x2d-no-tower-farthest-disabled.3mf",
        &spiral_by_object(),
    );
}
