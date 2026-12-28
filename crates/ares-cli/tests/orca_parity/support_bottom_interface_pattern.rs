//! Support/SupportParameters.hpp:88-91,147-162 and SupportCommon.cpp:1705-1715,1908,1916:
//! bottom-only interface contact_fill_pattern and base_interface_density parity.

use std::io::{Cursor, Read, Write};

use serde_json::{Value, json};

use crate::runner::{native_api_cli::sha, native_stream_case};

const UPSTREAM: (&str, &[&str]) = (
    "support-bottom-interface-pattern",
    &[
        "Support/SupportParameters.hpp:88-91,147-162",
        "Support/SupportCommon.cpp:1705-1715,1908,1916",
    ],
);

const PORCH: &[u8] =
    include_bytes!("../../../../tests/parity/support-blocker-sliced/x1c-porch-support-enabled.3mf");
const PORCH_SHA256: &str = "4905e782e513808268d49d6d7c36e23f2d201521ed7b4a649dfa716c278fff4e";

fn patch_project(changes: &[(&str, Value)]) -> Vec<u8> {
    assert_eq!(sha(PORCH), PORCH_SHA256, "porch base input SHA");
    let mut archive = zip::ZipArchive::new(Cursor::new(PORCH)).unwrap();
    let mut writer = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for index in 0..archive.len() {
        let mut entry = archive.by_index(index).unwrap();
        let mut bytes = Vec::new();
        entry.read_to_end(&mut bytes).unwrap();
        if entry.name() == "Metadata/project_settings.config" {
            let mut settings = serde_json::from_slice::<Value>(&bytes).unwrap();
            let map = settings.as_object_mut().unwrap();
            map.insert("enable_support".into(), json!("1"));
            map.insert("support_type".into(), json!("normal(auto)"));
            map.insert("support_on_build_plate_only".into(), json!("0"));
            map.insert("farthest_point_timelapse".into(), json!("0"));
            for (key, value) in changes {
                map.insert((*key).to_owned(), value.clone());
            }
            bytes = serde_json::to_vec(&settings).unwrap();
        }
        writer
            .start_file(
                entry.name(),
                zip::write::SimpleFileOptions::default().compression_method(entry.compression()),
            )
            .unwrap();
        writer.write_all(&bytes).unwrap();
    }
    writer.finish().unwrap().into_inner()
}

fn check_case(label: &str, changes: &[(&str, Value)]) {
    let project = patch_project(changes);
    let digest = sha(&project);
    native_stream_case::check(
        UPSTREAM,
        label,
        &project,
        &digest,
        (false, |reference, _| {
            assert!(
                reference.native.contains("; FEATURE: Support interface"),
                "expected active Support interface extrusions in Native output for {label}"
            );
        }),
    );
}

#[test]
fn bottom_only_zero_gap_auto_grid_matches_native() {
    check_case(
        "bottom-only-zero-gap-auto-grid",
        &[
            ("support_style", json!("grid")),
            ("support_interface_top_layers", json!("0")),
            ("support_interface_bottom_layers", json!("2")),
            ("support_top_z_distance", json!("0.2")),
            ("support_bottom_z_distance", json!("0")),
            ("support_interface_pattern", json!("auto")),
            ("support_bottom_interface_spacing", json!("0.5")),
        ],
    );
}

#[test]
fn bottom_only_zero_gap_auto_snug_matches_native() {
    check_case(
        "bottom-only-zero-gap-auto-snug",
        &[
            ("support_style", json!("snug")),
            ("support_interface_top_layers", json!("0")),
            ("support_interface_bottom_layers", json!("2")),
            ("support_top_z_distance", json!("0.2")),
            ("support_bottom_z_distance", json!("0")),
            ("support_interface_pattern", json!("auto")),
            ("support_bottom_interface_spacing", json!("0.5")),
        ],
    );
}

#[test]
fn bottom_only_zero_gap_auto_with_raft_matches_native() {
    check_case(
        "bottom-only-zero-gap-auto-raft1",
        &[
            ("support_style", json!("grid")),
            ("raft_layers", json!("1")),
            ("support_interface_top_layers", json!("0")),
            ("support_interface_bottom_layers", json!("2")),
            ("support_top_z_distance", json!("0.2")),
            ("support_bottom_z_distance", json!("0")),
            ("support_interface_pattern", json!("auto")),
            ("support_bottom_interface_spacing", json!("0.5")),
        ],
    );
}

#[test]
fn bottom_only_zero_top_gap_inherits_bottom_zero_gap_auto_matches_native() {
    check_case(
        "bottom-only-zero-top-gap-auto",
        &[
            ("support_style", json!("grid")),
            ("support_interface_top_layers", json!("0")),
            ("support_interface_bottom_layers", json!("2")),
            ("support_top_z_distance", json!("0")),
            ("support_bottom_z_distance", json!("0.2")),
            ("support_interface_pattern", json!("auto")),
            ("support_bottom_interface_spacing", json!("0.5")),
        ],
    );
}

#[test]
fn bottom_only_dense_spacing_auto_and_rectilinear_match_native() {
    for pattern in ["auto", "rectilinear"] {
        check_case(
            &format!("bottom-only-dense-{pattern}"),
            &[
                ("support_style", json!("grid")),
                ("support_interface_top_layers", json!("0")),
                ("support_interface_bottom_layers", json!("2")),
                ("support_top_z_distance", json!("0.2")),
                ("support_bottom_z_distance", json!("0.2")),
                ("support_interface_pattern", json!(pattern)),
                ("support_bottom_interface_spacing", json!("0")),
                ("support_base_pattern_spacing", json!("2.5")),
            ],
        );
    }
}

#[test]
fn bottom_only_soluble_base_interface_density_matches_native() {
    for (suffix, spacing) in [("sparse", "0.5"), ("dense", "0")] {
        check_case(
            &format!("bottom-only-soluble-base-interface-{suffix}"),
            &[
                ("support_style", json!("grid")),
                ("filament_soluble", json!(["1"])),
                ("support_interface_filament", json!("1")),
                ("support_filament", json!("0")),
                ("support_interface_top_layers", json!("0")),
                ("support_interface_bottom_layers", json!("3")),
                ("support_top_z_distance", json!("0.2")),
                ("support_bottom_z_distance", json!("0")),
                ("support_interface_pattern", json!("grid")),
                ("support_bottom_interface_spacing", json!(spacing)),
                ("support_base_pattern_spacing", json!("2.5")),
            ],
        );
    }
}

#[test]
fn top_and_bottom_interface_control_matches_native() {
    check_case(
        "top-and-bottom-control",
        &[
            ("support_style", json!("grid")),
            ("support_interface_top_layers", json!("2")),
            ("support_interface_bottom_layers", json!("2")),
            ("support_top_z_distance", json!("0.2")),
            ("support_bottom_z_distance", json!("0")),
            ("support_interface_pattern", json!("auto")),
            ("support_bottom_interface_spacing", json!("0.5")),
        ],
    );
}
