use std::fs;

use ares_core::{ConfigOverrides, GenerationMetadata, SlicerContext};
use serde_json::{Value, json};

use crate::{OrcaRunner, golden, runner::stages};

const ACROSS: &[u8] = include_bytes!("../../../../../../tests/parity/belt-placement/across.3mf");
const ARGS: [&str; 5] = ["--slice", "1", "--outputdir", "out", "input.3mf"];

#[tokio::test]
async fn matches_multi_placement_auto_brim_with_an_idle_second_slot_through_cli_and_api() {
    compare(
        "multi-placement-auto-brim-idle-slot",
        project(2, "auto_brim"),
    )
    .await;
}

#[tokio::test]
async fn matches_multi_placement_auto_brim_with_one_configured_slot_through_cli_and_api() {
    compare(
        "multi-placement-auto-brim-one-slot",
        project(1, "auto_brim"),
    )
    .await;
}

async fn compare(label: &str, input: Vec<u8>) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        crate::native_environment::skipped(
            "multi-placement belt brim parity requires Native OrcaSlicer",
        );
        return;
    };
    let work = runner.work_dir().join(format!("belt-brim-{label}"));
    let out = work.join("out");
    fs::create_dir_all(&out).unwrap();
    fs::write(work.join("input.3mf"), &input).unwrap();
    stages::run(
        runner.bin(),
        ARGS.map(str::to_owned),
        stages::Stage::Slice,
        &work,
    )
    .unwrap();
    fs::rename(&out, work.join("native")).unwrap();
    let native = fs::read(work.join("native/plate_1.gcode")).unwrap();
    assert!(
        native
            .windows(b";TYPE:Brim".len())
            .any(|window| window == b";TYPE:Brim")
    );
    fs::create_dir(&out).unwrap();
    let result = super::super::run_ares(&work);
    assert!(result.status.success(), "Ares exited in {work:?}");
    let cli = fs::read(out.join("plate_1.gcode")).unwrap();
    golden::compare_ordered_bytes_generator_only(&native, &cli)
        .unwrap_or_else(|error| panic!("CLI: {error}; {work:?}"));
    let api = crate::runner::application::slice_project_plate_validated(
        &input,
        GenerationMetadata::deterministic(2026, 1, 1, 0, 0, 0),
        None,
        &ConfigOverrides::default(),
        SlicerContext::new(0),
    )
    .await
    .unwrap_or_else(|error| panic!("public API: {error:?}; {work:?}"));
    golden::compare_ordered_bytes_generator_only(&native, &api)
        .unwrap_or_else(|error| panic!("public API: {error}; {work:?}"));
}

fn project(slots: usize, brim_type: &str) -> Vec<u8> {
    super::super::rewrite_project(ACROSS, |member, bytes| {
        if member != "Metadata/project_settings.config" {
            return bytes;
        }
        let mut config: serde_json::Map<String, Value> = serde_json::from_slice(&bytes).unwrap();
        if slots > 1 {
            super::super::multi_filament::configure_filaments(&mut config, slots);
        }
        config.extend(
            [
                ("brim_type", json!(brim_type)),
                ("brim_width", json!("4")),
                ("enable_support", json!("0")),
                ("enforce_support_layers", json!("0")),
                ("raft_layers", json!("0")),
                ("draft_shield", json!("disabled")),
            ]
            .into_iter()
            .map(|(key, value)| (key.to_owned(), value)),
        );
        serde_json::to_vec(&config).unwrap()
    })
}
