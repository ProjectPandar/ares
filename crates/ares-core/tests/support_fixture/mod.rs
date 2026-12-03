use std::io::{Cursor, Read as _, Write as _};

use serde_json::json;
use zip::{ZipArchive, ZipWriter, write::SimpleFileOptions};

use super::{CAPABILITY, NAME, OVERHANG, SECOND, UUID};

pub(super) fn shared_overhang() -> Vec<u8> {
    let mut input = ZipArchive::new(Cursor::new(OVERHANG)).unwrap();
    let mut output = ZipWriter::new(Cursor::new(Vec::new()));
    for index in 0..input.len() {
        let mut member = input.by_index(index).unwrap();
        let mut bytes = Vec::new();
        member.read_to_end(&mut bytes).unwrap();
        match member.name() {
            "3D/3dmodel.model" => bytes = shared_placement(bytes),
            "Metadata/model_settings.config" => bytes = shared_plate(bytes),
            "Metadata/project_settings.config" => bytes = selected_contouring(bytes),
            _ => {}
        }
        output
            .start_file(member.name(), SimpleFileOptions::default())
            .unwrap();
        output.write_all(&bytes).unwrap();
    }
    output.finish().unwrap().into_inner()
}

fn shared_placement(bytes: Vec<u8>) -> Vec<u8> {
    let model = String::from_utf8(bytes).unwrap();
    let (_, build) = model.split_once("<item ").unwrap();
    let (attributes, _) = build.split_once("/>").unwrap();
    let instance = attributes
        .replace("00000002-b1ec", "00000003-b1ec")
        .replace("110 110 0", "155 110 0");
    model
        .replace("</build>", &format!("<item {instance}/></build>"))
        .into_bytes()
}

fn shared_plate(bytes: Vec<u8>) -> Vec<u8> {
    let settings = String::from_utf8(bytes).unwrap();
    settings.replace("</plate>", r#"<model_instance><metadata key="object_id" value="2"/><metadata key="instance_id" value="1"/><metadata key="identify_id" value="15"/></model_instance></plate>"#).into_bytes()
}

fn selected_contouring(bytes: Vec<u8>) -> Vec<u8> {
    let mut settings: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
    settings["slicing_pipeline_plugin"] = json!([CAPABILITY, SECOND]);
    settings["plugins"] = json!([
        format!("{NAME};{UUID};{CAPABILITY}"),
        format!("{NAME};{UUID};{SECOND}")
    ]);
    settings["print_plugin_config_overrides"] = json!("[]");
    settings["zaa_enabled"] = json!("1");
    settings["wall_generator"] = json!("classic");
    settings["print_sequence"] = json!("by layer");
    serde_json::to_vec(&settings).unwrap()
}
