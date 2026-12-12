use std::fs;

use ares_core::{ConfigOverrides, GenerationMetadata, SlicerContext};
use serde_json::{Value, json};

use crate::{OrcaRunner, golden, runner::stages};

const MULTIPART_ONE_SLOT: &[u8] =
    include_bytes!("../../../../../../tests/parity/belt-placement/ir3-v2-multipart-one-slot.3mf");
const MULTIPART_TWO_SLOTS: &[u8] =
    include_bytes!("../../../../../../tests/parity/belt-placement/ir3-v2-multipart-two-slots.3mf");
const ARGS: [&str; 5] = ["--slice", "1", "--outputdir", "out", "input.3mf"];

#[tokio::test]
async fn matches_multipart_model_volume_support_through_cli_and_api() {
    compare("belt-support-multipart-volumes", support_project()).await;
}

#[test]
fn prints_default_support_on_a_multipart_belt_object() {
    compare_multipart_support(
        "belt-support-multipart-default",
        include_bytes!(
            "../../../../../../tests/parity/belt-placement/ir3-v2-multipart-default-support.3mf"
        ),
    );
}

#[test]
fn prints_snug_support_on_a_multipart_belt_object() {
    compare_multipart_support(
        "belt-support-multipart-snug",
        include_bytes!(
            "../../../../../../tests/parity/belt-placement/ir3-v2-multipart-snug-support.3mf"
        ),
    );
}

fn compare_multipart_support(name: &str, fixture: &[u8]) {
    super::super::compare_project_with_native(name, fixture.to_vec(), |native| {
        assert!(
            native.lines().any(|line| line.starts_with(";TYPE:Support")),
            "expected support extrusion in the reference output for {name}"
        );
    });
}

#[tokio::test]
async fn matches_two_slot_belt_filament_config_through_cli_and_api() {
    compare(
        "belt-support-two-slot-filament-config",
        support_project_from(MULTIPART_TWO_SLOTS, false),
    )
    .await;
}

async fn compare(label: &str, input: Vec<u8>) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        crate::native_environment::skipped(
            "multipart belt support parity requires Native OrcaSlicer",
        );
        return;
    };
    let work = runner.work_dir().join(label);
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
        String::from_utf8_lossy(&native)
            .lines()
            .any(|line| line == ";TYPE:Support")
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

fn support_project() -> Vec<u8> {
    support_project_from(MULTIPART_ONE_SLOT, true)
}

fn support_project_from(fixture: &[u8], normalize_defaults: bool) -> Vec<u8> {
    super::super::rewrite_project(fixture, |member, bytes| {
        if member != "Metadata/project_settings.config" {
            return bytes;
        }
        let mut config: serde_json::Map<String, Value> = serde_json::from_slice(&bytes).unwrap();
        config.extend(
            [
                ("enable_support", json!("1")),
                ("support_type", json!("normal(auto)")),
                ("support_style", json!("grid")),
                ("support_on_build_plate_only", json!("0")),
                ("brim_type", json!("no_brim")),
                ("brim_width", json!("0")),
                ("raft_layers", json!("0")),
                ("draft_shield", json!("disabled")),
                ("enable_belt_purge_tower", json!("0")),
            ]
            .into_iter()
            .map(|(key, value)| (key.to_owned(), value)),
        );
        if normalize_defaults {
            config.extend(
                [
                    ("compatible_process_expression_group", json!([""])),
                    ("filament_retract_length_nc", json!(["10"])),
                    ("pellet_flow_coefficient", json!(["0.4157"])),
                ]
                .into_iter()
                .map(|(key, value)| (key.to_owned(), value)),
            );
        }
        serde_json::to_vec(&config).unwrap()
    })
}
