use std::fs;

use serde_json::{Value, json};

use super::Witness;
use crate::object_emission_cases::belt_print::{
    self, ARGS, OrcaRunner, rejects_project, rewrite_project, run_ares, stages,
};

const STANDARD: &[u8] =
    include_bytes!("../../../../../../tests/parity/belt-placement/independent-heads-standard.3mf");
const STOCK: &[u8] =
    include_bytes!("../../../../../../tests/parity/belt-placement/independent-heads-stock.3mf");
const MATRIX_ERROR: &str = "Flush volumes matrix do not match to the correct size!";

#[test]
fn prints_with_both_independent_belt_heads() {
    compare("belt-independent-heads", STANDARD);
}

#[test]
fn prints_with_both_independent_heads_on_stock_belt_settings() {
    compare("belt-independent-heads-stock", STOCK);
}

#[test]
fn independent_heads_reject_a_wrong_size_matrix_without_a_rebuild_trigger() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        crate::native_environment::skipped("belt matrix rejection requires Native OrcaSlicer");
        return;
    };
    let input = edited(&[
        ("flush_volumes_matrix", json!(["0", "280", "280", "0"])),
        ("flush_multiplier", json!(["0.3", "1"])),
    ]);
    let work = runner.work_dir();
    let out = work.join("out");
    fs::create_dir(&out).unwrap();
    fs::write(work.join("input.3mf"), input).unwrap();
    let native = stages::run(
        runner.bin(),
        ARGS.map(str::to_owned),
        stages::Stage::Slice,
        work,
    )
    .unwrap_err()
    .captured
    .unwrap();
    assert!(!out.join("plate_1.gcode").exists(), "{work:?}");
    let report: Value =
        serde_json::from_slice(&fs::read(out.join("result.json")).unwrap()).unwrap();
    assert_eq!(report["return_code"], -100, "{work:?}");
    assert!(
        [&native.stdout, &native.stderr]
            .iter()
            .any(|log| String::from_utf8_lossy(log).contains(MATRIX_ERROR)),
        "Native did not reject the flush matrix in {work:?}"
    );
    fs::rename(&out, work.join("native")).unwrap();
    fs::create_dir(&out).unwrap();
    let actual = run_ares(work);
    assert!(!actual.status.success(), "{work:?}");
    assert!(!out.join("plate_1.gcode").exists(), "{work:?}");
    assert_eq!(
        String::from_utf8_lossy(&actual.stderr).trim(),
        format!("Error: {MATRIX_ERROR}"),
        "{work:?}"
    );
}

#[test]
fn rejects_clustered_or_incomplete_belt_head_columns() {
    for (key, value) in [
        ("extruder_max_nozzle_count", json!(["2"])),
        ("nozzle_volume_type", json!(["Standard"])),
    ] {
        rejects_project(Some("materials"), edited(&[(key, value)]));
    }
}

#[test]
fn independent_heads_reject_nonstatic_filament_assignments() {
    rejects_project(
        Some("materials"),
        edited(&[("enable_filament_dynamic_map", json!("1"))]),
    );

    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        crate::native_environment::skipped("plate Manual mode requires Native OrcaSlicer");
        return;
    };
    let input = rewrite_project(
        &edited(&[("filament_map", json!(["1", "2"]))]),
        |member, bytes| {
            if member != "Metadata/model_settings.config" {
                return bytes;
            }
            let xml = std::str::from_utf8(&bytes).unwrap();
            let saved_mode = r#"key="filament_map_mode" value="Auto For Flush""#;
            assert!(xml.contains(saved_mode));
            xml.replacen(saved_mode, r#"key="filament_map_mode" value="Manual""#, 1)
                .into_bytes()
        },
    );
    let work = runner.work_dir();
    let out = work.join("out");
    fs::create_dir(&out).unwrap();
    fs::write(work.join("input.3mf"), &input).unwrap();
    stages::run(
        runner.bin(),
        ARGS.map(str::to_owned),
        stages::Stage::Slice,
        work,
    )
    .unwrap();
    let native = fs::read_to_string(out.join("plate_1.gcode")).unwrap();
    assert!(
        native
            .lines()
            .any(|line| line == "; filament_map_mode = Manual"),
        "Native did not select the plate's Manual mode in {work:?}"
    );
    rejects_project(Some("materials"), input);
}

#[test]
fn independent_heads_reject_support_or_brim() {
    for edits in [
        &[("enable_support", json!("1"))][..],
        &[("enforce_support_layers", json!("2"))],
        &[
            ("brim_type", json!("outer_only")),
            ("brim_width", json!("4")),
        ],
    ] {
        rejects_project(Some("materials"), edited(edits));
    }
}

#[test]
fn independent_heads_reject_mixed_filaments() {
    rejects_project(
        Some("materials"),
        edited(&[
            ("filament_is_mixed", json!(["0", "1"])),
            ("filament_mixed_components", json!(["", "1,2"])),
        ]),
    );
}

#[test]
fn independent_heads_reject_active_belt_purge() {
    let input = rewrite_project(
        &edited(&[("enable_belt_purge_tower", json!("1"))]),
        |member, bytes| {
            if member != "Metadata/model_settings.config" {
                return bytes;
            }
            let xml = std::str::from_utf8(&bytes).unwrap();
            xml.replacen(
                "<object id=\"4\">",
                "<object id=\"4\"><metadata key=\"belt_purge_tower_object\" value=\"1\"/>",
                1,
            )
            .into_bytes()
        },
    );
    rejects_project(Some("materials"), input);
}

fn compare(label: &str, input: &[u8]) {
    belt_print::compare_project_with_native(label, input.to_vec(), |native| {
        let witness = Witness::of(native);
        assert_eq!(witness.selections(), [1, 0]);
        assert_eq!(witness.tools("Outer wall"), [0, 1]);
        for entry in [
            "; filament_map = 1,2",
            "; filament_nozzle_map = 0,1",
            "; flush_multiplier = 0.3,1",
            "; flush_volumes_matrix = 0,71,118,0,0,237,393,0",
        ] {
            assert!(native.lines().any(|line| line == entry), "missing {entry}");
        }
    });
}

fn edited(edits: &[(&str, Value)]) -> Vec<u8> {
    rewrite_project(STANDARD, |member, bytes| {
        if member != "Metadata/project_settings.config" {
            return bytes;
        }
        let mut config: Value = serde_json::from_slice(&bytes).unwrap();
        for (key, value) in edits {
            config[*key] = value.clone();
        }
        serde_json::to_vec(&config).unwrap()
    })
}
