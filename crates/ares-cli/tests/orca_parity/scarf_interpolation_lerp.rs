//! `libslic3r.h:313-317`: scarf slope Z/E and slow-down ramp use
//! `(1-t)*a + t*b`.

use std::io::{Cursor, Read, Write};

use ares_core::GenerationMetadata;
use serde_json::{Map, Value, json};
use zip::{ZipArchive, ZipWriter, write::SimpleFileOptions};

use crate::runner::{OrcaRunner, native_api_cli::NativeCase};

const CONTROL: &[u8] = include_bytes!("../../../../tests/parity/scarf-conditional/control.3mf");

fn patch_settings(source: &[u8], changes: &[(&str, Value)]) -> Vec<u8> {
    let mut reader = ZipArchive::new(Cursor::new(source)).unwrap();
    let mut writer = ZipWriter::new(Cursor::new(Vec::new()));
    for index in 0..reader.len() {
        let mut entry = reader.by_index(index).unwrap();
        let name = entry.name().to_owned();
        let mut bytes = Vec::new();
        entry.read_to_end(&mut bytes).unwrap();
        if name == "Metadata/project_settings.config" {
            let mut config: Map<String, Value> = serde_json::from_slice(&bytes).unwrap();
            for (key, value) in changes {
                config.insert((*key).to_owned(), value.clone());
            }
            bytes = serde_json::to_vec(&config).unwrap();
        }
        writer
            .start_file(name, SimpleFileOptions::default())
            .unwrap();
        writer.write_all(&bytes).unwrap();
    }
    writer.finish().unwrap().into_inner()
}

#[test]
fn scarf_slope_uses_original_lerp_formula() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let project = patch_settings(
        CONTROL,
        &[
            ("layer_height", json!("0.125")),
            ("seam_slope_type", json!("all")),
        ],
    );
    let case = NativeCase::slice(&runner, &project, "scarf-interpolation-");
    assert!(
        case.native
            .contains("G1 X109.964 Y114.425 Z.713 F9000 ; move to first perimeter point\n"),
        "native scarf slope did not reach the expected Z"
    );
    case.compare(GenerationMetadata::deterministic(2026, 8, 27, 0, 0, 0));
}
