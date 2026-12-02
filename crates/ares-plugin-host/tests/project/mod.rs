use std::io::{Cursor, Read as _, Write as _};

use ares_core::plugin::{CapabilityReference, PluginOption, PluginOptionKind, PluginOptionScope};
use ares_plugin_host::PluginDeclaration;
use serde_json::json;
use zip::{ZipArchive, ZipWriter, write::SimpleFileOptions};

const NAME: &str = "Comment Tools";
const UUID: &str = "1c53a7e0-7ccf-4f59-9f05-3ee741486b16";
const VERSION: &str = "1.0.0";
pub const CAPABILITY: &str = "append-comment";

pub fn declaration() -> PluginDeclaration {
    use PluginOptionScope::{Filament, Print, Printer};

    let options = [
        (
            "enabled",
            Filament,
            PluginOptionKind::Boolean { default: true },
        ),
        (
            "mode",
            Print,
            PluginOptionKind::Integer {
                default: 2,
                range: Some(1..=8),
            },
        ),
        (
            "mode",
            Printer,
            PluginOptionKind::Text {
                default: "fast".into(),
            },
        ),
    ];
    PluginDeclaration {
        reference: CapabilityReference {
            name: NAME.into(),
            uuid: UUID.into(),
            capability: CAPABILITY.into(),
        },
        version: VERSION.into(),
        options: options
            .into_iter()
            .map(|(key, scope, kind)| PluginOption {
                key: key.into(),
                label: key.into(),
                tooltip: String::new(),
                scope,
                kind,
            })
            .collect(),
    }
}

pub fn cube() -> Vec<u8> {
    let fixture = include_bytes!("../../../../tests/parity/mesh-edge-pairing/cube-control.3mf");
    let mut input = ZipArchive::new(Cursor::new(fixture)).unwrap();
    let mut output = ZipWriter::new(Cursor::new(Vec::new()));
    for index in 0..input.len() {
        let mut entry = input.by_index(index).unwrap();
        let mut bytes = Vec::new();
        entry.read_to_end(&mut bytes).unwrap();
        if entry.name() == "Metadata/project_settings.config" {
            let mut settings: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
            settings["plugins"] = json!([format!("{NAME};{UUID};{CAPABILITY}")]);
            settings["slicing_pipeline_plugin"] = json!([CAPABILITY]);
            settings["print_plugin_config_overrides"] = json!(
                json!([{
                    "plugin_key": UUID,
                    "capability": CAPABILITY,
                    "capability_type": "slicing-pipeline",
                    "plugin_version": VERSION,
                    "cap_config": {"mode": 7},
                }])
                .to_string()
            );
            bytes = serde_json::to_vec(&settings).unwrap();
        }
        output
            .start_file(entry.name(), SimpleFileOptions::default())
            .unwrap();
        output.write_all(&bytes).unwrap();
    }
    output.finish().unwrap().into_inner()
}
