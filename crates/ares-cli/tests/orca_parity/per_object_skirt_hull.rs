//! `Print.cpp:4115-4166,4167-4432,4649-4658` and `GCode.cpp:3925-3933`:
//! zero-loop per-object skirts contribute only emitting group hulls, offset
//! once, while the wipe tower stays a raw first-layer obstacle corner.

use std::io::{Cursor, Read, Write};

use serde_json::{Value, json};
use zip::{ZipArchive, ZipWriter, write::SimpleFileOptions};

use crate::{
    OrcaRunner,
    runner::{native_api_cli::NativeCase, repo_root},
};

fn rewrite_settings(source: &[u8], changes: &[(&str, Value)]) -> Vec<u8> {
    let mut archive = ZipArchive::new(Cursor::new(source)).unwrap();
    let mut writer = ZipWriter::new(Cursor::new(Vec::new()));
    let options = SimpleFileOptions::default();
    for member in 0..archive.len() {
        let mut entry = archive.by_index(member).unwrap();
        let mut bytes = Vec::new();
        entry.read_to_end(&mut bytes).unwrap();
        if entry.name() == "Metadata/project_settings.config" {
            let mut settings: Value = serde_json::from_slice(&bytes).unwrap();
            for (key, value) in changes {
                settings[*key] = value.clone();
            }
            bytes = serde_json::to_vec(&settings).unwrap();
        }
        writer.start_file(entry.name(), options).unwrap();
        writer.write_all(&bytes).unwrap();
    }
    writer.finish().unwrap().into_inner()
}

fn check(label: &str, fixture: &str, settings: &[(&str, Value)], expected_g29: Option<&str>) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let source = std::fs::read(repo_root().join(fixture)).unwrap();
    let project = rewrite_settings(&source, settings);
    let case = NativeCase::slice(&runner, &project, &format!("per-object-skirt-{label}-"));
    if let Some(expected) = expected_g29 {
        assert!(
            case.native.lines().any(|line| line.trim() == expected),
            "{label}: Native first-layer box premise missing ({expected})"
        );
    }
    case.compare(ares_core::GenerationMetadata::deterministic(
        2026, 12, 28, 0, 0, 0,
    ));
}

#[test]
fn per_object_skirt_first_layer_hull_matrix_by_layer() {
    let fixture = "tests/parity/type1-zero-area-flat-ironing/zero-flat-off.3mf";
    // Witness first so the old regrouped hull fails immediately.
    check(
        "by-layer-witness",
        fixture,
        &[
            ("skirt_loops", json!("0")),
            ("skirt_height", json!("1")),
            ("draft_shield", json!("disabled")),
            ("print_sequence", json!("by layer")),
            ("skirt_type", json!("perobject")),
        ],
        Some("G29 A X11.7522 Y115 I123.248 J132.29"),
    );
    let combinations = [
        ("0", "0", "disabled", "combined"),
        ("0", "0", "disabled", "perobject"),
        ("0", "0", "enabled", "combined"),
        ("0", "0", "enabled", "perobject"),
        ("0", "1", "disabled", "combined"),
        ("0", "1", "disabled", "perobject"),
        ("0", "1", "enabled", "combined"),
        ("0", "1", "enabled", "perobject"),
        ("1", "0", "disabled", "combined"),
        ("1", "0", "disabled", "perobject"),
        ("1", "0", "enabled", "combined"),
        ("1", "0", "enabled", "perobject"),
        ("1", "1", "disabled", "combined"),
        ("1", "1", "disabled", "perobject"),
        ("1", "1", "enabled", "combined"),
        ("1", "1", "enabled", "perobject"),
    ];
    for (loops, height, draft, skirt) in combinations {
        if (loops, height, draft, skirt) == ("0", "1", "disabled", "perobject") {
            continue;
        }
        let label = format!("by-layer-{loops}-{height}-{draft}-{skirt}");
        check(
            &label,
            fixture,
            &[
                ("skirt_loops", json!(loops)),
                ("skirt_height", json!(height)),
                ("draft_shield", json!(draft)),
                ("print_sequence", json!("by layer")),
                ("skirt_type", json!(skirt)),
            ],
            None,
        );
    }
}

#[test]
fn per_object_skirt_first_layer_hull_matrix_by_object() {
    let fixture = "tests/parity/bbl-layer-object-labels/one-object.3mf";
    let combinations = [
        ("0", "0", "disabled", "combined"),
        ("0", "0", "disabled", "perobject"),
        ("0", "0", "enabled", "combined"),
        ("0", "0", "enabled", "perobject"),
        ("0", "1", "disabled", "combined"),
        ("0", "1", "disabled", "perobject"),
        ("0", "1", "enabled", "combined"),
        ("0", "1", "enabled", "perobject"),
        ("1", "0", "disabled", "combined"),
        ("1", "0", "disabled", "perobject"),
        ("1", "0", "enabled", "combined"),
        ("1", "0", "enabled", "perobject"),
        ("1", "1", "disabled", "combined"),
        ("1", "1", "disabled", "perobject"),
        ("1", "1", "enabled", "combined"),
        ("1", "1", "enabled", "perobject"),
    ];
    for (loops, height, draft, skirt) in combinations {
        let label = format!("by-object-{loops}-{height}-{draft}-{skirt}");
        check(
            &label,
            fixture,
            &[
                ("skirt_loops", json!(loops)),
                ("skirt_height", json!(height)),
                ("draft_shield", json!(draft)),
                ("print_sequence", json!("by object")),
                ("skirt_type", json!(skirt)),
            ],
            None,
        );
    }
}
