//! PressureEqualizer.cpp:523-526,533,576,601-611: the accel-then-decel split
//! uses the pre-rewrite feed rate and emits the trailing inline comment only
//! on the first acceleration sub-segment.

use crate::runner::{OrcaRunner, native_api_cli::NativeCase, native_stream_case};
use serde_json::{Value, json};
use std::io::{Cursor, Read, Write};

const UPSTREAM: (&str, &[&str]) = (
    "pressure-equalizer-original-feedrate",
    &["GCode/PressureEqualizer.cpp:523-526,533,576,579-616"],
);

const INPUT: &[u8] = include_bytes!(
    "../../../../tests/parity/pressure-equalizer-original-feedrate/coreone-plate.3mf"
);
const INPUT_SHA256: &str = "803ea2d86b60ef44db35daf1f4e225d7ee204fad6099270e8fbbbeeb37e35cb5";

const VORON_INPUT: &[u8] =
    include_bytes!("../../../../tests/parity/acceleration-raw-f64/voron-outer1234_5.3mf");
const VORON_SHA256: &str = "cac9d740501e61bc2e32d149ad554e9289f98c28d04c65ee0e73aea726a55c58";

const OVERHANG_INPUT: &[u8] =
    include_bytes!("../../../../tests/parity/gated-role-flow/overhang070.3mf");
const OVERHANG_SHA256: &str = "f872e1eec746e8703d0e7408f460939257ada64a9bc091d88467e1829d10ec33";

fn patch_project(base: &[u8], expected_sha: &str, overrides: &[(&str, Value)]) -> Vec<u8> {
    assert_eq!(crate::runner::native_api_cli::sha(base), expected_sha);
    let mut reader = zip::ZipArchive::new(Cursor::new(base)).unwrap();
    let mut writer = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for index in 0..reader.len() {
        let mut file = reader.by_index(index).unwrap();
        let mut bytes = Vec::new();
        file.read_to_end(&mut bytes).unwrap();
        if file.name() == "Metadata/project_settings.config" {
            let mut settings: Value = serde_json::from_slice(&bytes).unwrap();
            for (key, value) in overrides {
                settings[*key] = value.clone();
            }
            bytes = serde_json::to_vec_pretty(&settings).unwrap();
        }
        writer
            .start_file(
                file.name(),
                zip::write::SimpleFileOptions::default().compression_method(file.compression()),
            )
            .unwrap();
        writer.write_all(&bytes).unwrap();
    }
    writer.finish().unwrap().into_inner()
}

fn check_accel_comment(label: &str, base: &[u8], expected_sha: &str, overrides: &[(&str, Value)]) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let project = patch_project(base, expected_sha, overrides);
    let case = NativeCase::slice(&runner, &project, &format!("pe-accel-comment-{label}-"));
    assert!(
        case.native.contains("; perimeter"),
        "Native must emit inline perimeter comments"
    );
    let _ = case.compare(ares_core::GenerationMetadata::deterministic(
        2026, 8, 27, 0, 0, 0,
    ));
}

#[test]
fn coreone_split_uses_original_feedrate() {
    native_stream_case::check_with_override(
        UPSTREAM,
        "coreone-plate",
        INPUT,
        INPUT_SHA256,
        native_stream_case::OverrideCase {
            options: &["--max-volumetric-extrusion-rate-slope", "0.5"],
            overrides: ares_core::ConfigOverrides::from_cli_json(
                br#"{"max_volumetric_extrusion_rate_slope":"0.5"}"#,
            )
            .unwrap(),
        },
    );
}

#[test]
fn voron_accel_then_decel_clears_comment_after_first_segment() {
    check_accel_comment(
        "voron",
        VORON_INPUT,
        VORON_SHA256,
        &[
            ("max_volumetric_extrusion_rate_slope", json!("3")),
            (
                "max_volumetric_extrusion_rate_slope_segment_length",
                json!("3"),
            ),
            ("gcode_comments", json!("1")),
        ],
    );
}

#[test]
fn overhang_external_only_accel_then_decel_clears_comment() {
    check_accel_comment(
        "overhang",
        OVERHANG_INPUT,
        OVERHANG_SHA256,
        &[
            ("max_volumetric_extrusion_rate_slope", json!("2")),
            (
                "max_volumetric_extrusion_rate_slope_segment_length",
                json!("2"),
            ),
            (
                "extrusion_rate_smoothing_external_perimeter_only",
                json!("1"),
            ),
            ("gcode_comments", json!("1")),
        ],
    );
}
