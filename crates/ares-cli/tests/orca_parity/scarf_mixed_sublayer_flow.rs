//! `GCode.cpp:9518-9524,9869-9870`: scarf slope flow and height markers on
//! mixed-color sublayers use the active sublayer flow ratio.

use std::io::{Cursor, Read, Write};

use ares_core::GenerationMetadata;
use serde_json::{Map, Value, json};
use zip::{ZipArchive, ZipWriter, write::SimpleFileOptions};

use crate::runner::{OrcaRunner, native_api_cli::NativeCase};

const FIXED_EQUAL: &[u8] =
    include_bytes!("../../../../tests/parity/mixed-filament-runtime/fixed-equal-split.3mf");
const PARTS_CONTROL: &[u8] =
    include_bytes!("../../../../tests/parity/mixed-filament-runtime/parts-control.3mf");
const VOLUMETRIC_CAP: &[u8] = include_bytes!(
    "../../../../tests/parity/mixed-overhang-reference-flow/volumetric-cap-lifted.3mf"
);

fn patch_settings(source: &[u8], changes: &[(&str, &str)]) -> Vec<u8> {
    let mut reader = ZipArchive::new(Cursor::new(source)).unwrap();
    let mut writer = ZipWriter::new(Cursor::new(Vec::new()));
    for index in 0..reader.len() {
        let mut entry = reader.by_index(index).unwrap();
        let name = entry.name().to_owned();
        let mut bytes = Vec::new();
        entry.read_to_end(&mut bytes).unwrap();
        if name == "Metadata/project_settings.config" {
            let mut config: Map<String, Value> = serde_json::from_slice(&bytes).unwrap();
            for &(key, value) in changes {
                config.insert(key.to_owned(), json!(value));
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

fn check(label: &str, source: &[u8], changes: &[(&str, &str)]) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let project = patch_settings(source, changes);
    let case = NativeCase::slice(&runner, &project, &format!("scarf-sublayer-{label}-"));
    assert!(case.native.contains("; LAYER_HEIGHT: 0.1\n"), "{label}");
    case.compare(GenerationMetadata::deterministic(2026, 8, 27, 0, 0, 0));
}

#[test]
fn scarf_on_split_mixed_sublayer_uses_sublayer_flow() {
    check(
        "fixed-equal",
        FIXED_EQUAL,
        &[("seam_slope_type", "external")],
    );
    check(
        "parts-control",
        PARTS_CONTROL,
        &[("seam_slope_type", "external")],
    );
    check(
        "volumetric-cap",
        VOLUMETRIC_CAP,
        &[("seam_slope_type", "external")],
    );
}

#[test]
fn scarf_outer_wall_first_keeps_sublayer_height_marker() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let project = patch_settings(
        FIXED_EQUAL,
        &[
            ("seam_slope_type", "external"),
            ("wall_sequence", "outer wall/inner wall"),
        ],
    );
    let case = NativeCase::slice(&runner, &project, "scarf-sublayer-outer-first-");
    assert!(
        case.native
            .contains("; FEATURE: Outer wall\n; LINE_WIDTH: 0.42\n; LAYER_HEIGHT: 0.1\n"),
        "{}",
        case.root.display()
    );
    case.compare(GenerationMetadata::deterministic(2026, 8, 27, 0, 0, 0));
}
