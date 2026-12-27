//! Shared Native resave helper for spiral saved-project parity inputs.

use std::{
    fs,
    io::{Cursor, Read, Write},
};

use serde_json::Value;

use crate::runner::{OrcaRunner, stages};

fn apply_edits(config: &mut Value, edits: &[(&str, Value)]) {
    let map = config.as_object_mut().unwrap();
    for (key, value) in edits {
        map.insert((*key).to_owned(), value.clone());
    }
}

fn rewrite_spiral_metadata(xml: &mut String, spiral: &str) {
    let (needle, replacement) = match spiral {
        "plate" => (
            "<plate>",
            "<plate>\n    <metadata key=\"spiral_mode\" value=\"true\"/>",
        ),
        "object" => (
            "</object>",
            "<metadata key=\"spiral_mode\" value=\"1\"/>\n  </object>",
        ),
        _ => unreachable!("unknown spiral origin {spiral}"),
    };
    *xml = xml.replace(needle, replacement);
}

fn rewrite_settings(source: &[u8], edits: &[(&str, Value)], spiral: Option<&str>) -> Vec<u8> {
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
            if name == "Metadata/model_settings.config"
                && let Some(spiral) = spiral
            {
                let mut xml = String::from_utf8(data).unwrap();
                rewrite_spiral_metadata(&mut xml, spiral);
                data = xml.into_bytes();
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

pub(super) fn native_resave(
    runner: &OrcaRunner,
    root: &std::path::Path,
    source: &[u8],
    edits: &[(&str, Value)],
) -> Vec<u8> {
    native_resave_with_spiral(runner, root, source, edits, None)
}

pub(super) fn native_resave_with_spiral(
    runner: &OrcaRunner,
    root: &std::path::Path,
    source: &[u8],
    edits: &[(&str, Value)],
    spiral: Option<&str>,
) -> Vec<u8> {
    let pre = root.join("pre.3mf");
    let saved = root.join("saved.3mf");
    fs::write(&pre, rewrite_settings(source, edits, spiral)).unwrap();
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
