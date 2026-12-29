use std::{
    fs,
    io::{Cursor, Read, Write},
    path::Path,
};

use serde_json::{Value, json};

pub(super) const FIXED: &str = "tests/parity/mixed-filament-runtime/fixed-whole.3mf";
const STL: &str = "tests/parity/direct-stl-process-compatibility/cube10.stl";
pub(super) const FILAMENT: &str = "tests/parity/direct-stl-process-compatibility/filament.json";
const SETTINGS: &str = "Metadata/project_settings.config";

#[derive(Clone, Copy)]
pub(super) enum Fixture {
    Orphan,
    InvalidValue,
    Warning,
    WarningPost,
}

fn rewrite(project: &[u8], mut edit: impl FnMut(&mut serde_json::Map<String, Value>)) -> Vec<u8> {
    let mut archive = zip::ZipArchive::new(Cursor::new(project)).unwrap();
    let mut output = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for index in 0..archive.len() {
        let mut member = archive.by_index(index).unwrap();
        let options =
            zip::write::SimpleFileOptions::default().compression_method(member.compression());
        let mut bytes = Vec::new();
        member.read_to_end(&mut bytes).unwrap();
        if member.name() == SETTINGS {
            let mut value: Value = serde_json::from_slice(&bytes).unwrap();
            edit(value.as_object_mut().unwrap());
            bytes = serde_json::to_vec(&value).unwrap();
        }
        output.start_file(member.name(), options).unwrap();
        output.write_all(&bytes).unwrap();
    }
    output.finish().unwrap().into_inner()
}

fn base_fixture() -> Vec<u8> {
    fs::read(super::repo_root().join(FIXED)).unwrap()
}

fn orphan_fixture() -> Vec<u8> {
    rewrite(&base_fixture(), |settings| {
        settings.insert(
            "filament_settings_id".into(),
            json!(["Bambu PLA Basic @BBL X1C", "Bambu PLA Basic @BBL X1C"]),
        );
        settings.insert("enable_mixed_color_sublayer".into(), json!("1"));
        settings.insert("filament_mixed_components".into(), json!(["", "", "1,2"]));
        let group = settings["inherits_group"].as_array().unwrap()[..4].to_vec();
        settings.insert("inherits_group".into(), Value::Array(group));
    })
}

fn invalid_value_fixture() -> Vec<u8> {
    rewrite(&base_fixture(), |settings| {
        settings.insert("layer_height".into(), json!("0"));
    })
}

fn warning_fixture(with_post: bool) -> Vec<u8> {
    rewrite(&base_fixture(), |settings| {
        let group = settings["inherits_group"].as_array().unwrap();
        let mut padded = group.clone();
        padded.push(group.last().unwrap().clone());
        settings.insert("inherits_group".into(), Value::Array(padded));
        if with_post {
            settings.insert("post_process".into(), json!(["/bin/true"]));
        }
    })
}

pub(super) fn write_inputs(work: &Path, fixture: Fixture) -> [&'static str; 2] {
    fs::create_dir_all(work).unwrap();
    let root = super::repo_root();
    fs::copy(root.join(STL), work.join("cube10.stl")).unwrap();
    fs::copy(root.join(FILAMENT), work.join("filament.json")).unwrap();
    fs::write(work.join("damaged.stl"), "damaged").unwrap();
    fs::write(work.join("bad.json"), "{ nope").unwrap();
    fs::write(
        work.join("type.json"),
        r#"{"type":"machine","name":"x","from":"elsewhere"}"#,
    )
    .unwrap();
    let (name, bytes) = match fixture {
        Fixture::Orphan => ("orphan.3mf", orphan_fixture()),
        Fixture::InvalidValue => ("invalid-value.3mf", invalid_value_fixture()),
        Fixture::Warning => ("warning.3mf", warning_fixture(false)),
        Fixture::WarningPost => ("warning.3mf", warning_fixture(true)),
    };
    fs::write(work.join(name), bytes).unwrap();
    [name, "cube10.stl"]
}
