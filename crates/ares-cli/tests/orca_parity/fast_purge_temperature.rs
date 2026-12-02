use std::io::Cursor;

use ares_core::GenerationMetadata;
use serde_json::{Value, json};

use crate::{OrcaRunner, runner::native_api_cli::NativeCase};

const PROJECT: &[u8] =
    include_bytes!("../../../../tests/parity/m1020-filament-change/towerless-change.3mf");

fn fast_purge_project(temperature: &str) -> Vec<u8> {
    let mut input = zip::ZipArchive::new(Cursor::new(PROJECT)).unwrap();
    let mut output = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for index in 0..input.len() {
        let mut file = input.by_index(index).unwrap();
        if file.name() == "Metadata/project_settings.config" {
            let mut settings: Value = serde_json::from_reader(&mut file).unwrap();
            settings["prime_volume_mode"] = json!("Fast");
            settings["filament_flush_temp_fast"] = json!([temperature, temperature]);
            output
                .start_file(file.name(), zip::write::SimpleFileOptions::default())
                .unwrap();
            serde_json::to_writer(&mut output, &settings).unwrap();
        } else {
            output.raw_copy_file(file).unwrap();
        }
    }
    output.finish().unwrap().into_inner()
}

#[test]
fn fast_purge_uses_configured_filament_temperature() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    for (temperature, target) in [("0", "T240"), ("245", "T245")] {
        let case = NativeCase::slice(
            &runner,
            &fast_purge_project(temperature),
            &format!("fast-purge-{temperature}-"),
        );
        assert!(case.native.lines().any(|line| {
            line.starts_with("M620.1 E ")
                && line.split_ascii_whitespace().any(|word| word == target)
        }));
        case.compare(GenerationMetadata::default());
    }
}
