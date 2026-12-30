use std::io::{Cursor, Read, Write};

use ares_core::GenerationMetadata;
use serde_json::{Value, json};

use crate::{OrcaRunner, runner::native_api_cli::NativeCase};

const PROJECT: &[u8] = include_bytes!(
    "../../../../tests/parity/filament-group-flush-mechanisms/x2d_pla_five_filaments_equal_cost_first_assignment.3mf"
);

fn manual_second_head_project() -> Vec<u8> {
    let mut source = zip::ZipArchive::new(Cursor::new(PROJECT)).unwrap();
    let mut dest = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for index in 0..source.len() {
        let mut file = source.by_index(index).unwrap();
        if file.name() == "Metadata/project_settings.config" {
            let mut settings: Value = serde_json::from_reader(&mut file).unwrap();
            settings["filament_map_mode"] = json!("Manual");
            settings["filament_map"] = json!(["2", "2", "2", "2", "2"]);
            dest.start_file(file.name(), zip::write::SimpleFileOptions::default())
                .unwrap();
            serde_json::to_writer(&mut dest, &settings).unwrap();
        } else if file.name() == "Metadata/model_settings.config" {
            let mut xml = String::new();
            file.read_to_string(&mut xml).unwrap();
            xml = xml.replace(
                "key=\"filament_map_mode\" value=\"Auto For Flush\"",
                "key=\"filament_map_mode\" value=\"Manual\"",
            );
            xml = xml.replace(
                "key=\"filament_maps\" value=\"1 1 1 1 1\"",
                "key=\"filament_maps\" value=\"2 2 2 2 2\"",
            );
            dest.start_file(file.name(), zip::write::SimpleFileOptions::default())
                .unwrap();
            dest.write_all(xml.as_bytes()).unwrap();
        } else {
            dest.raw_copy_file(file).unwrap();
        }
    }
    dest.finish().unwrap().into_inner()
}

#[test]
fn manual_map_uses_variant_slot_for_retraction_defaults() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let case = NativeCase::slice(
        &runner,
        &manual_second_head_project(),
        "variant-retraction-",
    );
    assert!(case.native.lines().any(|line| line == "G1 E-3 F1200"));
    case.compare(GenerationMetadata::default());
}
