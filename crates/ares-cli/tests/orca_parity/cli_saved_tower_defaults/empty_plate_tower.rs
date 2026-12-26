//! PartPlate.cpp:8537-8696 & OrcaSlicer.cpp:4701,6480-6515: reload plate
//! membership when `<plate>` metadata has no `<model_instance>` entries so
//! prime tower placement clamps inside printable bounds.

use std::io::{Cursor, Read, Write};

use crate::{OrcaRunner, runner::native_api_cli::NativeCase};

const SAVED: &[u8] =
    include_bytes!("../../../../../tests/parity/interface-shells/two-region-prism.3mf");

#[test]
fn empty_plate_metadata_clamps_prime_tower_like_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let project = empty_plate_tower_project();
    let case = NativeCase::slice(&runner, &project, "empty-plate-prime-tower-");
    case.compare(ares_core::GenerationMetadata::deterministic(
        1980, 1, 1, 0, 0, 0,
    ));
}

fn empty_plate_tower_project() -> Vec<u8> {
    let mut source = zip::ZipArchive::new(Cursor::new(SAVED)).unwrap();
    let mut output = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for index in 0..source.len() {
        let mut file = source.by_index(index).unwrap();
        let mut bytes = Vec::new();
        file.read_to_end(&mut bytes).unwrap();
        match file.name() {
            "Metadata/project_settings.config" => {
                let mut config: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
                config["wipe_tower_y"] = serde_json::json!(["220"]);
                bytes = serde_json::to_vec(&config).unwrap();
            }
            "Metadata/model_settings.config" => {
                let mut xml = String::from_utf8(bytes).unwrap();
                let start = xml.find("<model_instance>").unwrap();
                let end = xml.find("</model_instance>").unwrap() + "</model_instance>".len();
                xml.replace_range(start..end, "");
                bytes = xml.into_bytes();
            }
            _ => {}
        }
        output
            .start_file(file.name(), zip::write::SimpleFileOptions::DEFAULT)
            .unwrap();
        output.write_all(&bytes).unwrap();
    }
    output.finish().unwrap().into_inner()
}
