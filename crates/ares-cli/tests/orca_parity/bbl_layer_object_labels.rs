#![cfg(target_os = "linux")]

//! GCode.cpp:2585-2601,5139-5203: global inventory and live layer skip sets.

#[cfg(target_os = "linux")]
use std::{
    fs,
    io::{Cursor, Read, Write},
};

#[cfg(target_os = "linux")]
use ares_core::GenerationMetadata;
#[cfg(target_os = "linux")]
use serde_json::{Value, json};

use crate::runner::{native_api_cli::NativeCase, native_stream_case};
#[cfg(target_os = "linux")]
use crate::{OrcaRunner, native_wall_clock::result_comparison_bytes, runner::application};

#[test]
fn two_object_inventory_and_layer_envelopes() {
    check(
        "two-object",
        include_bytes!("../../../../tests/parity/bbl-layer-object-labels/two-object.3mf"),
        "e78d0feba53df6318deb96929eb0620d5392f16a88832fb4ffd75969b853ed28",
        (true, |native, _| {
            let layers = assert_layer_masks(native, &[45, 56]);
            assert_eq!(layers.len(), 50);
            assert!(layers.iter().all(|ids| ids == &[45, 56]));
        }),
    );
}

#[test]
fn differing_heights_follow_live_layer_membership() {
    check(
        "differing-heights",
        include_bytes!("../../../../tests/parity/bbl-layer-object-labels/differing-heights.3mf"),
        "cf61c496ff6f3e2f2802e3b77da11aee9520480c69f87211cd8a639b0b625b63",
        (true, |native, _| {
            let layers = assert_layer_masks(native, &[45, 56]);
            let first_single = layers.iter().position(|ids| ids == &[45]).unwrap();
            assert!(first_single > 0 && first_single < layers.len());
            assert!(layers[..first_single].iter().all(|ids| ids == &[45, 56]));
            assert!(layers[first_single..].iter().all(|ids| ids == &[45]));
        }),
    );
}

#[test]
fn one_object_bbl_has_no_layer_envelope() {
    check(
        "one-object",
        include_bytes!("../../../../tests/parity/bbl-layer-object-labels/one-object.3mf"),
        "858fee95543f6bc6b773930197852d778579dd3ef4b4d782da5a019708665f64",
        (false, |native, _| {
            assert!(
                native
                    .native
                    .lines()
                    .any(|line| line == "; model label id: 45")
            );
            assert!(!native.native.contains("; object ids of layer "));
            assert!(!native.native.contains("; object ids of this layer"));
        }),
    );
}

#[test]
fn empty_gui_template_still_has_layer_envelopes() {
    check(
        "empty-template",
        include_bytes!("../../../../tests/parity/bbl-layer-object-labels/empty-template.3mf"),
        "bed39b49300df0bf8c164b4e11dd28a7795f2b3c2e2ed5f8285a72cc285093f3",
        (true, |native, _| {
            let layers = assert_layer_masks(native, &[45, 56]);
            assert_eq!(layers.len(), 50);
            let lines = native.native.lines().collect::<Vec<_>>();
            for (index, line) in lines.iter().enumerate() {
                if line.starts_with("; object ids of layer ") {
                    assert!(lines[index + 2].starts_with("; object ids of this layer"));
                }
            }
        }),
    );
}

#[test]
fn non_bbl_has_no_bbl_inventory_or_envelopes() {
    check(
        "non-bbl",
        include_bytes!("../../../../tests/parity/bbl-layer-object-labels/non-bbl.3mf"),
        "33980328409429587aa8d6b2d97be1d5755c010917113018f2c8fb2bf2e6ffe5",
        (false, |native, _| {
            assert!(!native.native.contains("; model label id:"));
            assert!(!native.native.contains("; object ids of layer "));
            assert!(!native.native.lines().any(|line| line.starts_with("M624 ")));
            assert!(!native.native.lines().any(|line| line == "M625"));
        }),
    );
}

fn check(
    label: &str,
    project: &[u8],
    sha: &str,
    qualification: (bool, impl Fn(&NativeCase, &NativeCase)),
) {
    native_stream_case::check(
        (
            "bbl-layer-labels",
            &[
                "GCode.cpp:2585-2601::m_label_objects_ids",
                "GCode.cpp:5139-5144::layer_object_label_ids",
                "GCode.cpp:5147-5203::insert_timelapse_gcode",
                "GCode.cpp:7318-7347::_encode_label_ids_to_base64",
            ],
        ),
        label,
        project,
        sha,
        qualification,
    );
}

fn assert_layer_masks(native: &NativeCase, inventory: &[u32]) -> Vec<Vec<u32>> {
    let lines = native.native.lines().collect::<Vec<_>>();
    let header = lines
        .iter()
        .find_map(|line| line.strip_prefix("; model label id: "))
        .unwrap();
    assert_eq!(parse_ids(header), inventory);
    let mut layers = Vec::new();
    let mut ends = 0;
    for (index, line) in lines.iter().enumerate() {
        if let Some(start) = line.strip_prefix("; object ids of layer ") {
            let (number, ids) = start.split_once(" start: ").unwrap();
            assert_eq!(number.parse::<usize>().unwrap(), layers.len() + 1);
            let ids = parse_ids(ids);
            let mask = ids.iter().fold(0_u64, |mask, id| {
                mask | (1 << inventory.binary_search(id).unwrap())
            });
            let encoded = lines[index + 1].strip_prefix("M624 ").unwrap();
            assert_eq!(decode_mask(encoded), mask);
            layers.push(ids);
        }
        if let Some(end) = line.strip_prefix("; object ids of this layer") {
            let (number, ids) = end.split_once(" end: ").unwrap();
            assert_eq!(number.parse::<usize>().unwrap(), ends + 1);
            assert_eq!(parse_ids(ids), layers[ends]);
            assert_eq!(lines[index + 1], "M625");
            ends += 1;
        }
    }
    assert!(!layers.is_empty());
    assert_eq!(layers.len(), ends);
    layers
}

fn parse_ids(text: &str) -> Vec<u32> {
    text.split(',').map(|id| id.parse().unwrap()).collect()
}

fn decode_mask(text: &str) -> u64 {
    const ALPHABET: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut bytes = Vec::new();
    let mut bits = 0_u32;
    let mut count = 0;
    for byte in text.bytes().take_while(|&byte| byte != b'=') {
        bits = (bits << 6) | ALPHABET.iter().position(|&symbol| symbol == byte).unwrap() as u32;
        count += 6;
        if count >= 8 {
            count -= 8;
            bytes.push((bits >> count) as u8);
        }
    }
    u64::from_le_bytes(bytes.try_into().unwrap())
}

#[cfg(target_os = "linux")]
fn with_project_settings(fixture: &[u8], edits: &[(&str, &str)]) -> Vec<u8> {
    let mut input = zip::ZipArchive::new(Cursor::new(fixture)).unwrap();
    let mut output = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for index in 0..input.len() {
        let mut file = input.by_index(index).unwrap();
        let mut bytes = Vec::new();
        file.read_to_end(&mut bytes).unwrap();
        if file.name() == "Metadata/project_settings.config" {
            let mut settings: Value = serde_json::from_slice(&bytes).unwrap();
            for (key, value) in edits {
                settings[*key] = json!(value);
            }
            bytes = serde_json::to_vec(&settings).unwrap();
        }
        output
            .start_file(file.name(), zip::write::SimpleFileOptions::DEFAULT)
            .unwrap();
        output.write_all(&bytes).unwrap();
    }
    output.finish().unwrap().into_inner()
}

#[cfg(target_os = "linux")]
#[test]
fn bbl_btt_thumbnail_gates_exclude_object_and_label_inventory() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let one = include_bytes!("../../../../tests/parity/bbl-layer-object-labels/one-object.3mf");
    let two = include_bytes!("../../../../tests/parity/bbl-layer-object-labels/two-object.3mf");

    // `GCode.cpp:4237-4268,8240`: `has_BTT_thumbnail` skips the header block where BBL
    // sets `m_enable_exclude_object = true` and populates `m_label_objects_ids`.
    let single_off = with_project_settings(
        one,
        &[("thumbnails", "32x32/BTT_TFT"), ("exclude_object", "0")],
    );
    let case = NativeCase::slice_live(&runner, &single_off, "bbl-btt-single-excl0-");
    assert!(!case.native.contains("; HEADER_BLOCK_START"));
    assert!(!case.native.lines().any(|line| line.starts_with("M624 ")));
    assert!(!case.native.lines().any(|line| line == "M625"));
    let api_gcode = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap()
        .block_on(application::slice_project_plate_validated(
            &single_off,
            GenerationMetadata::default(),
            None,
            &ares_core::ConfigOverrides::default(),
            ares_core::SlicerContext::new(0),
        ))
        .unwrap();
    let api_text = std::str::from_utf8(&api_gcode).unwrap();
    assert!(!api_text.lines().any(|line| line.starts_with("M624 ")));
    assert!(!api_text.lines().any(|line| line == "M625"));
    assert!(
        api_gcode == case.native.as_bytes(),
        "API BTT G-code differed from Native at {:?}",
        case.root
    );
    let cli_out = case.root.join("ares.cli.gcode");
    let cli = application::cli_command()
        .args(["slice", "-o"])
        .arg(&cli_out)
        .arg(case.root.join("input.3mf"))
        .output()
        .unwrap();
    assert!(cli.status.success(), "CLI failed at {:?}", case.root);
    assert!(
        fs::read(&cli_out).unwrap() == case.native.as_bytes(),
        "CLI BTT G-code differed from Native at {:?}",
        case.root
    );

    for (tag, fixture, exclude) in [
        ("single-excl1", one.as_slice(), "1"),
        ("two-obj-excl0", two.as_slice(), "0"),
    ] {
        let dir = tempfile::Builder::new()
            .prefix(&format!("bbl-btt-{tag}-"))
            .tempdir()
            .unwrap();
        let input = dir.path().join("input.3mf");
        fs::write(
            &input,
            with_project_settings(
                fixture,
                &[("thumbnails", "32x32/BTT_TFT"), ("exclude_object", exclude)],
            ),
        )
        .unwrap();
        let native = runner.custom_gcode_reference(&input).unwrap();
        assert!(
            String::from_utf8_lossy(&native.stderr).contains("Unknown label object id!"),
            "{tag}: Native stderr was {:?}",
            String::from_utf8_lossy(&native.stderr)
        );
        let output = application::cli_command()
            .args(["slice", "-o"])
            .arg(dir.path().join("plate_1.gcode"))
            .arg(&input)
            .output()
            .unwrap();
        assert_eq!(output.status.code(), Some(156), "{tag}: exit code differs");
        assert_eq!(output.stdout, native.stdout, "{tag}: stdout differs");
        assert_eq!(
            String::from_utf8_lossy(&output.stderr),
            String::from_utf8_lossy(&native.stderr),
            "{tag}: stderr differs"
        );
        assert_eq!(
            result_comparison_bytes(&fs::read(dir.path().join("result.json")).unwrap()),
            result_comparison_bytes(&native.result_json),
            "{tag}: result.json differs"
        );
    }
}
