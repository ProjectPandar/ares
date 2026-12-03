use std::io::{Cursor, Read as _, Write as _};

use serde_json::{Value, json};
use zip::{ZipArchive, ZipWriter, write::SimpleFileOptions};

use super::{CAPABILITY, NAME, SECOND, UUID};

#[derive(Clone, Copy)]
pub(super) enum Fixture {
    Sloped,
    SharedSloped,
    FirstLayerOnly,
}

pub(super) fn sloped_roof(zaa: bool, selected: bool) -> Vec<u8> {
    let selection: &[_] = if selected { &[CAPABILITY] } else { &[] };
    roof_project(Fixture::Sloped, zaa, selection)
}

fn roof_mesh(bytes: Vec<u8>, fixture: Fixture) -> Vec<u8> {
    // Same slope as the sloped-roof Native parity control: rise 2 mm over 10 mm.
    let mut model = String::from_utf8(bytes).unwrap();
    for (x, y, height) in [(0, 0, "5"), (0, 10, "5"), (10, 0, "7"), (10, 10, "7")] {
        let z = if matches!(fixture, Fixture::FirstLayerOnly) {
            "0.2"
        } else {
            height
        };
        model = model.replace(
            &format!(r#"<vertex x="{x}" y="{y}" z="2"/>"#),
            &format!(r#"<vertex x="{x}" y="{y}" z="{z}"/>"#),
        );
    }
    model.into_bytes()
}

fn shared_placement(bytes: Vec<u8>) -> Vec<u8> {
    let model = String::from_utf8(bytes).unwrap();
    let (_, build) = model.split_once("<item ").unwrap();
    let (attributes, _) = build.split_once("/>").unwrap();
    let instance = attributes
        .replace("00000002-b1ec", "00000003-b1ec")
        .replace("110 110 0", "145 110 0");
    model
        .replace("</build>", &format!("<item {instance}/></build>"))
        .into_bytes()
}

fn shared_plate(bytes: Vec<u8>) -> Vec<u8> {
    let settings = String::from_utf8(bytes).unwrap();
    settings.replace("</plate>", r#"<model_instance><metadata key="object_id" value="2"/><metadata key="instance_id" value="1"/><metadata key="identify_id" value="15"/></model_instance></plate>"#).into_bytes()
}

pub(super) fn roof_project(fixture: Fixture, zaa: bool, selection: &[&str]) -> Vec<u8> {
    let cube = include_bytes!("../../../../tests/parity/mesh-edge-pairing/cube-control.3mf");
    let mut input = ZipArchive::new(Cursor::new(cube)).unwrap();
    let mut output = ZipWriter::new(Cursor::new(Vec::new()));
    for index in 0..input.len() {
        let mut member = input.by_index(index).unwrap();
        let mut bytes = Vec::new();
        member.read_to_end(&mut bytes).unwrap();
        match member.name() {
            "3D/Objects/cube10.stl_1.model" => bytes = roof_mesh(bytes, fixture),
            "3D/3dmodel.model" if matches!(fixture, Fixture::SharedSloped) => {
                bytes = shared_placement(bytes);
            }
            "Metadata/model_settings.config" if matches!(fixture, Fixture::SharedSloped) => {
                bytes = shared_plate(bytes);
            }
            "Metadata/project_settings.config" => {
                let mut settings: Value = serde_json::from_slice(&bytes).unwrap();
                settings["slicing_pipeline_plugin"] = json!(selection);
                let mut plugins = vec![format!("{NAME};{UUID};{CAPABILITY}")];
                if matches!(fixture, Fixture::SharedSloped) {
                    plugins.push(format!("{NAME};{UUID};{SECOND}"));
                    settings["ironing_type"] = json!("top");
                }
                settings["plugins"] = json!(plugins);
                settings["print_plugin_config_overrides"] = json!("[]");
                settings["zaa_enabled"] = json!(if zaa { "1" } else { "0" });
                settings["wall_generator"] = json!("classic");
                settings["brim_type"] = json!("no_brim");
                settings["enable_support"] = json!("0");
                settings["enable_arc_fitting"] = json!("0");
                bytes = serde_json::to_vec(&settings).unwrap();
            }
            _ => {}
        }
        output
            .start_file(member.name(), SimpleFileOptions::default())
            .unwrap();
        output.write_all(&bytes).unwrap();
    }
    output.finish().unwrap().into_inner()
}
