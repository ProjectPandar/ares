//! Slicing.cpp:234-305,807-870 and PrintObject.cpp:3805-3834, object range heights.
//! Native references use the existing slice_case cache; optional missing Native
//! returns before producing comparison artifacts. No frozen fallback.
#[path = "object_layer_height_ranges_runtime.rs"]
mod runtime;

use std::fs;

use ares_core::{ConfigOverrides, GenerationMetadata, SlicerContext};
use serde_json::json;
use sha2::{Digest, Sha256};

use crate::runner::{
    ExportedCase, OrcaRunner, profile_entry::plater_archive::rewrite_archive,
};

const INPUT: &[u8] = include_bytes!(
    "../../../../../.generated-fixtures/tests/parity/validation/object-range-layer-height.3mf"
);

#[tokio::test]
async fn object_range_layer_height_changes_layer_schedule_and_overhang_seam() {
    compare_range(
        "overhang-seam",
        (INPUT, INPUT),
        "3ec731e53adf384f224ce7fa8cb498288f56c6d42a225a148bad6edde6a4c7ce",
        &[
            ";Z:0.3",
            ";HEIGHT:0.3",
            ";Z:0.4",
            ";HEIGHT:0.1",
            ";Z:0.5",
            ";HEIGHT:0.1",
            ";Z:0.6",
            ";HEIGHT:0.1",
        ],
    )
    .await;
}

async fn compare_range(
    label: &str,
    (input, native_input): (&[u8], &[u8]),
    expected_hash: &str,
    expected_layers: &[&str],
) {
    let hash = Sha256::digest(input)
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect::<String>();
    assert_eq!(hash, expected_hash);
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let mut builder = tempfile::Builder::new();
    builder.prefix("object-range-height-");
    let directory = if std::env::var_os("ARES_PARITY_ARTIFACT_ROOT").is_some() {
        builder.tempdir_in(crate::artifacts::root_from_env().unwrap())
    } else {
        builder.tempdir()
    }
    .unwrap()
    .keep();
    let project_path = directory.join("input.3mf");
    fs::write(&project_path, native_input).unwrap();
    let output_dir = directory.join("native");
    fs::create_dir(&output_dir).unwrap();
    let reference = runner
        .slice_case(&ExportedCase {
            label: format!("object-range-height/{label}"),
            project: native_input.to_vec(),
            project_path,
            output_dir,
        })
        .unwrap()
        .reference;
    fs::write(directory.join("native.gcode"), &reference).unwrap();
    let layers = std::str::from_utf8(&reference)
        .unwrap()
        .lines()
        .filter(|line| line.starts_with(";Z:") || line.starts_with(";HEIGHT:"))
        .collect::<Vec<_>>();
    assert_eq!(layers, expected_layers);
    let actual = crate::runner::application::slice_project_plate_validated(
        input,
        GenerationMetadata::default(),
        None,
        &ConfigOverrides::default(),
        SlicerContext::new(0),
    )
    .await;
    if let Ok(gcode) = &actual {
        fs::write(directory.join("ares.gcode"), gcode).unwrap();
    }
    fs::write(
        directory.join("result.json"),
        serde_json::to_vec_pretty(&json!({
            "case": label,
            "input_sha256": hash,
            "native_layers": layers,
            "native_bytes": reference.len(),
            "native_sha256": crate::runner::cache_identity::raw_digest(&reference),
            "native_artifacts": runner.work,
            "ares": actual.as_ref().map(|bytes| bytes.len()).map_err(ToString::to_string),
        }))
        .unwrap(),
    )
    .unwrap();
    let actual = actual.unwrap_or_else(|error| panic!("{error}; artifacts {directory:?}"));
    crate::golden::compare_ordered_bytes_generator_only(&reference, &actual)
        .unwrap_or_else(|error| panic!("{error}; artifacts {directory:?}"));
}
#[tokio::test]
async fn object_range_height_boundaries_match_native_full_output() {
    for (label, input, hash, layers) in [
        (
            "overlap",
            include_bytes!(
                "../../../../../.generated-fixtures/tests/parity/validation/object-range-layer-height-overlap.3mf"
            )
            .as_slice(),
            "24800e0230c63aad5bda090939c5ebe87807e140aa5349860983b655a6f48f3e",
            &[
                ";Z:0.3",
                ";HEIGHT:0.3",
                ";Z:0.4",
                ";HEIGHT:0.1",
                ";Z:0.5",
                ";HEIGHT:0.1",
                ";Z:0.65",
                ";HEIGHT:0.15",
            ][..],
        ),
        (
            "gap-top",
            include_bytes!(
                "../../../../../.generated-fixtures/tests/parity/validation/object-range-layer-height-gap-top.3mf"
            )
            .as_slice(),
            "8447e4ec88a437bea683cf4283cf23feb4bcaf4a72e62292afd38de614a59b8a",
            &[
                ";Z:0.3",
                ";HEIGHT:0.3",
                ";Z:0.5",
                ";HEIGHT:0.2",
                ";Z:0.65",
                ";HEIGHT:0.15",
            ][..],
        ),
        (
            "epsilon",
            include_bytes!(
                "../../../../../.generated-fixtures/tests/parity/validation/object-range-layer-height-epsilon.3mf"
            )
            .as_slice(),
            "a28749b6c4386b9e6edaeeafc4335b8f43fde072cf2e38015ac62634fff77a97",
            &[
                ";Z:0.3",
                ";HEIGHT:0.3",
                ";Z:0.5",
                ";HEIGHT:0.2",
                ";Z:0.65",
                ";HEIGHT:0.15",
            ][..],
        ),
    ] {
        compare_range(label, (input, input), hash, layers).await;
    }
}

/// The original dereferences the missing `layer_height` of a range (`Slicing.cpp:259`) and
/// crashes, and its window always writes one. The reference is therefore the same project with
/// the normal height written out in that range.
#[tokio::test]
async fn range_without_a_layer_height_keeps_the_normal_height() {
    let input = include_bytes!(
        "../../../../../.generated-fixtures/tests/parity/validation/object-range-layer-height-mixed.3mf"
    );
    let region_only = r#"<option opt_key="wall_loops">2</option>"#;
    let explicit = rewrite_archive(input, |name, text| {
        (name == "Metadata/layer_config_ranges.xml").then(|| {
            assert_eq!(text.matches(region_only).count(), 1);
            text.replace(
                region_only,
                &format!(r#"<option opt_key="layer_height">0.2</option>{region_only}"#),
            )
        })
    });
    compare_range(
        "region-only",
        (input, &explicit),
        "f24e673affadc3268b1ada5407f340784455c4fab82c54349be28f9bd78e3b9c",
        &[
            ";Z:0.3",
            ";HEIGHT:0.3",
            ";Z:0.4",
            ";HEIGHT:0.1",
            ";Z:0.5",
            ";HEIGHT:0.1",
            ";Z:0.7",
            ";HEIGHT:0.2",
        ],
    )
    .await;
}
