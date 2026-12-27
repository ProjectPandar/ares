//! `GCode.cpp:6684-6685`: `; LAYER_HEIGHT:` / `;HEIGHT:` subtracts consecutive
//! layer Z coordinates in `f32` (`float(print_z) - m_last_layer_z`) before
//! `%g` formatting.

use std::io::{Cursor, Read, Write};

use serde_json::{Value, json};

use crate::{OrcaRunner, runner::native_api_cli::NativeCase};

const BASE: &[u8] = include_bytes!("../../../../tests/parity/raft-contact-first-flow/control.3mf");

fn patch_project(overrides: &[(&str, Value)]) -> Vec<u8> {
    let mut source = zip::ZipArchive::new(Cursor::new(BASE)).unwrap();
    let mut output = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for index in 0..source.len() {
        let mut file = source.by_index(index).unwrap();
        let mut bytes = Vec::new();
        file.read_to_end(&mut bytes).unwrap();
        if file.name() == "Metadata/project_settings.config" {
            let mut config: Value = serde_json::from_slice(&bytes).unwrap();
            let map = config.as_object_mut().unwrap();
            for (key, value) in overrides {
                map.insert((*key).to_owned(), value.clone());
            }
            bytes = serde_json::to_vec(&config).unwrap();
        }
        output
            .start_file(file.name(), zip::write::SimpleFileOptions::DEFAULT)
            .unwrap();
        output.write_all(&bytes).unwrap();
    }
    output.finish().unwrap().into_inner()
}

fn assert_layer_height_matches_native(
    prefix: &str,
    overrides: &[(&str, Value)],
    expected_tag: &str,
) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let project = patch_project(overrides);
    let case = NativeCase::slice(&runner, &project, prefix);
    assert!(
        case.native.contains(expected_tag),
        "expected `{expected_tag}` in Native G-code at {:?}",
        case.root
    );
    case.compare(ares_core::GenerationMetadata::deterministic(
        1980, 1, 1, 0, 0, 0,
    ));
}

#[test]
fn layer_height_tag_f32_subtraction_rounding_matches_native() {
    assert_layer_height_matches_native(
        "layer-height-f32-sub-",
        &[
            ("initial_layer_print_height", json!("0.2")),
            ("layer_height", json!("0.2751515")),
        ],
        ";HEIGHT:0.275151\n",
    );
}

#[test]
fn layer_height_tag_exact_control_matches_native() {
    assert_layer_height_matches_native(
        "layer-height-f32-ctrl-",
        &[
            ("initial_layer_print_height", json!("0.2")),
            ("layer_height", json!("0.2")),
        ],
        ";HEIGHT:0.2\n",
    );
}
