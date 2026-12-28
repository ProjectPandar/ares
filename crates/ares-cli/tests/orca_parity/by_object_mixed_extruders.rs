use std::io::{Cursor, Read, Write};

use ares_core::GenerationMetadata;

use crate::{OrcaRunner, runner::native_api_cli::NativeCase};

pub(super) fn patch_project(base: &[u8], pairs: &[(&str, serde_json::Value)]) -> Vec<u8> {
    let mut reader = zip::ZipArchive::new(Cursor::new(base)).unwrap();
    let mut out = Cursor::new(Vec::new());
    {
        let mut writer = zip::ZipWriter::new(&mut out);
        let options = zip::write::SimpleFileOptions::default()
            .compression_method(zip::CompressionMethod::Deflated);
        for index in 0..reader.len() {
            let mut file = reader.by_index(index).unwrap();
            let name = file.name().to_owned();
            let mut data = Vec::new();
            file.read_to_end(&mut data).unwrap();
            if name == "Metadata/project_settings.config" {
                let mut config: serde_json::Value = serde_json::from_slice(&data).unwrap();
                let object = config.as_object_mut().unwrap();
                object.extend(
                    pairs
                        .iter()
                        .map(|(key, value)| ((*key).to_owned(), value.clone())),
                );
                data = serde_json::to_vec(&config).unwrap();
            }
            writer.start_file(name, options).unwrap();
            writer.write_all(&data).unwrap();
        }
        writer.finish().unwrap();
    }
    out.into_inner()
}

fn by_object(base: &[u8]) -> Vec<u8> {
    patch_project(base, &[("print_sequence", serde_json::json!("by object"))])
}

#[test]
fn by_object_mixed_sublayer_repeats_toolchange_with_slot_lookup() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let fixed_split =
        include_bytes!("../../../../tests/parity/mixed-filament-runtime/fixed-split.3mf");
    let painted_gradient =
        include_bytes!("../../../../tests/parity/mixed-filament-runtime/painted-gradient.3mf");
    let fixed_off =
        include_bytes!("../../../../tests/parity/mixed-overhang-reference-flow/fixed-off.3mf");
    let fixed_split_tower =
        include_bytes!("../../../../tests/parity/mixed-filament-runtime/fixed-split-tower.3mf");
    for (label, project) in [
        ("fixed-split", by_object(fixed_split)),
        ("painted-gradient", by_object(painted_gradient)),
        ("fixed-off", by_object(fixed_off)),
        ("fixed-split-tower", by_object(fixed_split_tower)),
    ] {
        let case = NativeCase::slice(
            &runner,
            &project,
            &format!("by-object-mixed-extruder-{label}-"),
        );
        case.compare(GenerationMetadata::default());
    }
}
