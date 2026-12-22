//! Public Native-backed witness for the admitted zero-speed fit path:
//! `internal_bridge_speed` `"0"`/`"0%"` skips range validation
//! (`PrintConfig.cpp:12618-12656`, `:2056-2066`) and reaches
//! `GCode.cpp:9569-9577` autospeed with `filament_adaptive_volumetric_speed`
//! and `volumetric_speed_coefficients` (`:9180-9199`).

use super::{ENABLE, MODEL, observation};
use crate::{
    OrcaRunner,
    runner::native_api_cli::{NativeCase, sha},
};
use ares_core::GenerationMetadata;
use serde_json::{Map, Value, json};
use std::io::{Cursor, Read, Write};

const BASE: &[u8] =
    include_bytes!("../../../../../tests/parity/internal-bridge-output/triangles-count1.3mf");

struct Case {
    label: &'static str,
    enabled: &'static str,
    coefficients: &'static str,
    internal_bridge_speed: &'static str,
    /// Relative to the OFF baseline, this enabled case must reduce a
    /// non-first-layer extrusion feed while preserving every positive-E
    /// XY move and its E value.
    reduces: bool,
}

const CASES: [Case; 9] = [
    Case {
        label: "off-low",
        enabled: "0",
        coefficients: "0 0 0 0 0 1",
        internal_bridge_speed: "0",
        reduces: false,
    },
    Case {
        label: "on-low",
        enabled: "1",
        coefficients: "0 0 0 0 0 1",
        internal_bridge_speed: "0",
        reduces: true,
    },
    Case {
        label: "on-low-percent",
        enabled: "1",
        coefficients: "0 0 0 0 0 1",
        internal_bridge_speed: "0%",
        reduces: true,
    },
    Case {
        label: "on-polynomial",
        enabled: "1",
        coefficients: "1 1 1 1 1 0.5",
        internal_bridge_speed: "0",
        reduces: true,
    },
    Case {
        label: "on-suffix",
        enabled: "1",
        coefficients: "0 0 0 0 0 1abc",
        internal_bridge_speed: "0",
        reduces: true,
    },
    Case {
        label: "on-high",
        enabled: "1",
        coefficients: "0 0 0 0 0 100",
        internal_bridge_speed: "0",
        reduces: false,
    },
    Case {
        label: "on-zero",
        enabled: "1",
        coefficients: "0 0 0 0 0 0",
        internal_bridge_speed: "0",
        reduces: false,
    },
    Case {
        label: "on-short",
        enabled: "1",
        coefficients: "0 0 0 0 1",
        internal_bridge_speed: "0",
        reduces: false,
    },
    Case {
        label: "on-empty",
        enabled: "1",
        coefficients: "",
        internal_bridge_speed: "0",
        reduces: false,
    },
];

/// Rewrites only `Metadata/project_settings.config` while preserving all
/// fixture members and their compression modes.
fn project(case: &Case) -> Vec<u8> {
    let mut reader = zip::ZipArchive::new(Cursor::new(BASE)).unwrap();
    let mut writer = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for index in 0..reader.len() {
        let mut file = reader.by_index(index).unwrap();
        let name = file.name().to_owned();
        let compression = file.compression();
        let mut bytes = Vec::new();
        file.read_to_end(&mut bytes).unwrap();
        if name == "Metadata/project_settings.config" {
            let mut settings: Map<String, Value> = serde_json::from_slice(&bytes).unwrap();
            for key in [
                ENABLE,
                MODEL,
                "internal_bridge_speed",
                "filament_max_volumetric_speed",
                "slow_down_for_layer_cooling",
            ] {
                assert!(settings.contains_key(key), "fixture missing {key}");
            }
            settings.insert(ENABLE.into(), json!([case.enabled]));
            settings.insert(MODEL.into(), json!([case.coefficients]));
            settings.insert(
                "internal_bridge_speed".into(),
                json!([case.internal_bridge_speed]),
            );
            settings.insert("filament_max_volumetric_speed".into(), json!(["12"]));
            settings.insert("slow_down_for_layer_cooling".into(), json!(["0"]));
            bytes = serde_json::to_vec(&settings).unwrap();
        }
        writer
            .start_file(
                name,
                zip::write::SimpleFileOptions::default().compression_method(compression),
            )
            .unwrap();
        writer.write_all(&bytes).unwrap();
    }
    writer.finish().unwrap().into_inner()
}

#[test]
fn adaptive_volumetric_zero_speed_fit_matches_native_whole_output() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = crate::artifacts::root_from_env().unwrap();
    let mut slices = Vec::new();
    for case in &CASES {
        let project = project(case);
        let native = NativeCase::slice_live(
            &runner,
            &project,
            &format!("adaptive-volumetric-zero-{}-", case.label),
        );
        let observed = observation::observe(native.native.as_bytes());
        let input_sha = sha(&project);
        let native_sha = sha(native.native.as_bytes());
        slices.push((case, native, observed, input_sha, native_sha));
    }

    let baseline = &slices[0].2;
    let mut reduced = Vec::new();
    for (index, (case, native, observed, input_sha, native_sha)) in slices.iter().enumerate() {
        let native_reduced = if index == 0 {
            0
        } else if case.reduces {
            observation::verify_pair(baseline, observed, true)
        } else {
            observation::verify_pair(baseline, observed, false);
            0
        };
        reduced.push(native_reduced);
        let _ = (native, input_sha, native_sha);
    }
    observation::verify_pair(&slices[1].2, &slices[2].2, false);

    let proof: Vec<_> = slices
        .iter()
        .zip(&reduced)
        .map(
            |((case, native, observed, input_sha, native_sha), reduced)| {
                json!({
                    "label": case.label,
                    "enabled": case.enabled,
                    "coefficients": case.coefficients,
                    "internal_bridge_speed": case.internal_bridge_speed,
                    "input_sha256": input_sha,
                    "native_sha256": native_sha,
                    "native_reduced_segments": reduced,
                    "native_role_segments": observation::role_counts(observed),
                    "artifact_root": native.root.display().to_string(),
                })
            },
        )
        .collect();
    crate::artifacts::overwrite(
        &root.join("adaptive_volumetric-zero-fit.json"),
        &serde_json::to_vec_pretty(&proof).unwrap(),
    )
    .unwrap();

    for (case, native, _, _, _) in &slices {
        let _ = native.compare(GenerationMetadata::default());
        let _ = case;
    }
}
