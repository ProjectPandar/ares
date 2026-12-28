//! Support/SupportMaterial.cpp:556-558, SupportCommon.cpp:61-183, and
//! ExclusionVolumeGeometry.cpp:58-69,99-184: exclusion-volume trimming of
//! normal supports and rafts.

use std::io::{Cursor, Read, Write};

use serde_json::{Value, json};

use crate::runner::{native_api_cli::sha, native_stream_case};

const UPSTREAM: (&str, &[&str]) = (
    "support-exclusion-volumes",
    &[
        "Support/SupportMaterial.cpp:556-558",
        "Support/SupportCommon.cpp:61-183",
        "ExclusionVolumeGeometry.cpp:58-69,99-184",
    ],
);

const OVERHANG: &[u8] =
    include_bytes!("../../../../tests/parity/support-contact-overlap/x1c-grid-interface.3mf");
const OVERHANG_SHA256: &str = "51ee28a8b08f5de32219f96a4e411ed42ecffd17d0f5184ade5536a43a9ded05";

const PORCH: &[u8] =
    include_bytes!("../../../../tests/parity/support-blocker-sliced/x1c-porch-support-enabled.3mf");
const PORCH_SHA256: &str = "4905e782e513808268d49d6d7c36e23f2d201521ed7b4a649dfa716c278fff4e";

fn patch_project(base: &[u8], expected_sha: &str, changes: &[(&str, Value)]) -> Vec<u8> {
    assert_eq!(sha(base), expected_sha, "base input SHA");
    let mut archive = zip::ZipArchive::new(Cursor::new(base)).unwrap();
    let mut writer = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for index in 0..archive.len() {
        let mut entry = archive.by_index(index).unwrap();
        let mut bytes = Vec::new();
        entry.read_to_end(&mut bytes).unwrap();
        if entry.name() == "Metadata/project_settings.config" {
            let mut settings = serde_json::from_slice::<Value>(&bytes).unwrap();
            let map = settings.as_object_mut().unwrap();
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

fn check_case(base: &[u8], expected_sha: &str, label: &str, changes: &[(&str, Value)]) {
    let project = patch_project(base, expected_sha, changes);
    let digest = sha(&project);
    native_stream_case::check(
        UPSTREAM,
        label,
        &project,
        &digest,
        (false, |reference, _| {
            assert!(
                reference.native.contains("; FEATURE: Support"),
                "expected active Support extrusions in Native output for {label}"
            );
        }),
    );
}

#[test]
fn grid_support_under_overhang_trimmed_by_shared_collision_volume() {
    check_case(
        OVERHANG,
        OVERHANG_SHA256,
        "grid-shared-under-overhang",
        &[
            ("enable_support", json!("1")),
            ("support_type", json!("normal(auto)")),
            ("support_style", json!("grid")),
            ("bed_exclude_volume_mode", json!("shared")),
            (
                "bed_exclude_volumes",
                json!("0..4.5;118x122,124x122,124x134,118x134"),
            ),
        ],
    );
}

#[test]
fn snug_support_trimmed_by_shared_collision_volume() {
    check_case(
        OVERHANG,
        OVERHANG_SHA256,
        "snug-shared-under-overhang",
        &[
            ("enable_support", json!("1")),
            ("support_type", json!("normal(auto)")),
            ("support_style", json!("snug")),
            ("bed_exclude_volume_mode", json!("shared")),
            (
                "bed_exclude_volumes",
                json!("0..4.8;118x122,124x122,124x134,118x134"),
            ),
        ],
    );
}

#[test]
fn raft_only_trimmed_by_shared_collision_volume() {
    check_case(
        OVERHANG,
        OVERHANG_SHA256,
        "raft-only-shared-volume",
        &[
            ("enable_support", json!("0")),
            ("raft_layers", json!("3")),
            ("raft_expansion", json!("8")),
            ("bed_exclude_volume_mode", json!("shared")),
            (
                "bed_exclude_volumes",
                json!("0..1.5;118x122,124x122,124x134,118x134"),
            ),
        ],
    );
}

#[test]
fn raft_with_normal_support_trimmed_by_shared_collision_volume() {
    check_case(
        OVERHANG,
        OVERHANG_SHA256,
        "raft-with-support-shared-volume",
        &[
            ("enable_support", json!("1")),
            ("support_type", json!("normal(auto)")),
            ("support_style", json!("grid")),
            ("raft_layers", json!("3")),
            ("raft_expansion", json!("8")),
            ("bed_exclude_volume_mode", json!("shared")),
            (
                "bed_exclude_volumes",
                json!("0..4.5;118x122,124x122,124x134,118x134"),
            ),
        ],
    );
}

#[test]
fn per_extruder_collision_volume_trims_normal_support() {
    check_case(
        OVERHANG,
        OVERHANG_SHA256,
        "per-extruder-under-overhang",
        &[
            ("enable_support", json!("1")),
            ("support_type", json!("normal(auto)")),
            ("support_style", json!("grid")),
            ("bed_exclude_volume_mode", json!("per_extruder")),
            (
                "extruder_bed_exclude_volumes",
                json!(["0..4.5;118x122,124x122,124x134,118x134"]),
            ),
        ],
    );
}

#[test]
fn mid_height_z_band_trims_only_overlapping_support_layers() {
    check_case(
        OVERHANG,
        OVERHANG_SHA256,
        "mid-z-band-trim",
        &[
            ("enable_support", json!("1")),
            ("support_type", json!("normal(auto)")),
            ("support_style", json!("grid")),
            ("bed_exclude_volume_mode", json!("shared")),
            (
                "bed_exclude_volumes",
                json!("1.6..3.6;118x122,124x122,124x134,118x134"),
            ),
        ],
    );
}

#[test]
fn bottom_contact_and_interface_trimmed_by_z_band_collision_volume() {
    check_case(
        PORCH,
        PORCH_SHA256,
        "porch-bottom-contact-z-band",
        &[
            ("enable_support", json!("1")),
            ("support_type", json!("normal(auto)")),
            ("support_style", json!("grid")),
            ("support_on_build_plate_only", json!("0")),
            ("bed_exclude_volume_mode", json!("shared")),
            (
                "bed_exclude_volumes",
                json!("4.2..7.0;126x118,136x118,136x138,126x138"),
            ),
        ],
    );
}

#[test]
fn legacy_2d_bed_exclude_area_leaves_support_untrimmed_control() {
    check_case(
        OVERHANG,
        OVERHANG_SHA256,
        "legacy-2d-exclude-area-control",
        &[
            ("enable_support", json!("1")),
            ("support_type", json!("normal(auto)")),
            ("support_style", json!("grid")),
            ("raft_layers", json!("2")),
            ("raft_expansion", json!("8")),
            ("bed_exclude_volumes", json!("")),
            (
                "bed_exclude_area",
                json!(["116x122", "120x122", "120x134", "116x134"]),
            ),
        ],
    );
}
