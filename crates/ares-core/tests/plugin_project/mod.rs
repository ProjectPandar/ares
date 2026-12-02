use std::io::{Cursor, Read as _, Write as _};

use serde_json::json;
use zip::{ZipArchive, ZipWriter, write::SimpleFileOptions};

pub const NAME: &str = "Test Fill Tools";
pub const UUID: &str = "58cb48b9-91b1-4e0a-b019-db3963eb4664";
pub const CAPABILITY: &str = "clear-fill";

pub fn cube_with_selection(selected: bool) -> Vec<u8> {
    let selection: &[_] = if selected { &[CAPABILITY] } else { &[] };
    cube_with_settings(|settings| {
        settings["slicing_pipeline_plugin"] = json!(selection);
        settings["plugins"] = json!([format!("{NAME};{UUID};{CAPABILITY}")]);
        settings["print_plugin_config_overrides"] = json!("[]");
    })
}

pub fn cube_with_settings(edit: impl FnOnce(&mut serde_json::Value)) -> Vec<u8> {
    let cube = include_bytes!("../../../../tests/parity/mesh-edge-pairing/cube-control.3mf");
    with_settings(cube, edit)
}

pub fn with_settings(project: &[u8], edit: impl FnOnce(&mut serde_json::Value)) -> Vec<u8> {
    let mut archive = ZipArchive::new(Cursor::new(project)).unwrap();
    let mut output = ZipWriter::new(Cursor::new(Vec::new()));
    let mut edit = Some(edit);
    for index in 0..archive.len() {
        let mut file = archive.by_index(index).unwrap();
        let mut bytes = Vec::new();
        file.read_to_end(&mut bytes).unwrap();
        if file.name() == "Metadata/project_settings.config" {
            let mut settings: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
            edit.take().unwrap()(&mut settings);
            bytes = serde_json::to_vec(&settings).unwrap();
        }
        output
            .start_file(file.name(), SimpleFileOptions::default())
            .unwrap();
        output.write_all(&bytes).unwrap();
    }
    output.finish().unwrap().into_inner()
}
