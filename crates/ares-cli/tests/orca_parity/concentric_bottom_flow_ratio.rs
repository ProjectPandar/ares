//! `GCode.cpp:9480-9486`, `FillBase.cpp:207-210`, `FillConcentric.cpp:22,115-205`:
//! full-density concentric bottom surfaces must scale `mm3_per_mm` by
//! `bottom_solid_infill_flow_ratio` just like sparse concentric and line fills.

use std::io::{Cursor, Read, Write};

use serde_json::{Value, json};

use crate::{OrcaRunner, runner::native_api_cli::NativeCase};

const BASE: &[u8] =
    include_bytes!("../../../../tests/parity/concentric-thick-polyline-rotation/x1c.3mf");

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

fn assert_concentric_flow_matches_native(prefix: &str, overrides: &[(&str, Value)]) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let project = patch_project(overrides);
    let case = NativeCase::slice(&runner, &project, prefix);
    assert!(
        case.native.contains("; FEATURE: Bottom surface\n"),
        "expected Bottom surface feature in Native G-code"
    );
    case.compare(ares_core::GenerationMetadata::deterministic(
        1980, 1, 1, 0, 0, 0,
    ));
}

#[test]
fn concentric_bottom_flow_ratio_underextrusion_matches_native() {
    assert_concentric_flow_matches_native(
        "concentric-bot-flow-090-",
        &[
            ("bottom_surface_pattern", json!("concentric")),
            ("top_surface_pattern", json!("concentric")),
            ("bottom_solid_infill_flow_ratio", json!("0.9")),
            ("top_solid_infill_flow_ratio", json!(["1.12"])),
        ],
    );
}

#[test]
fn concentric_bottom_flow_ratio_overextrusion_matches_native() {
    assert_concentric_flow_matches_native(
        "concentric-bot-flow-115-",
        &[
            ("bottom_surface_pattern", json!("concentric")),
            ("bottom_solid_infill_flow_ratio", json!("1.15")),
        ],
    );
}

#[test]
fn concentric_bottom_flow_ratio_unity_control_matches_native() {
    assert_concentric_flow_matches_native(
        "concentric-bot-flow-100-",
        &[
            ("bottom_surface_pattern", json!("concentric")),
            ("bottom_solid_infill_flow_ratio", json!("1")),
        ],
    );
}
