//! `Brim.cpp:687–720`: the current object's physical tool owns the collision mask.

use std::fs;

use ares_core::{ConfigOverrides, GenerationMetadata, SlicerContext};
use serde_json::json;

use super::{BrimProject, brim_segments, project_with_settings, volume_definition};
use crate::runner::{OrcaRunner, application, native_api_cli::NativeCase};

const J1: BrimProject = BrimProject {
    archive: include_bytes!(
        "../../../../../../tests/parity/brim-collision-volumes/j1-per-extruder.3mf"
    ),
    bounds: [(161.5, 168.0), (50.0, 136.0)],
    split_y: Some(95.0),
    tool_matches_band: true,
};

fn check(label: &str, active_tool: Option<usize>) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let volumes = (0..2)
        .map(|tool| {
            if active_tool == Some(tool) {
                volume_definition("0..0.25", J1.bounds)
            } else {
                String::new()
            }
        })
        .collect::<Vec<_>>();
    let project = project_with_settings(J1.archive, |settings| {
        settings.insert("extruder_bed_exclude_volumes".to_owned(), json!(volumes));
    });
    let native = NativeCase::slice_live(&runner, &project, label);
    let reference = brim_segments(&native.native, &J1);
    for (tool, counts) in reference.iter().enumerate() {
        assert!(counts.segments > 0, "Native must print a brim on T{tool}");
        assert_eq!(
            counts.crossings == 0,
            active_tool == Some(tool),
            "Native rectangle crossings on T{tool}"
        );
    }

    let api = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap()
        .block_on(application::slice_project_plate_validated(
            &project,
            GenerationMetadata::deterministic(2026, 8, 27, 0, 0, 0),
            None,
            &ConfigOverrides::default(),
            SlicerContext::new(0),
        ))
        .unwrap();
    fs::write(native.root.join("ares.api.gcode"), &api).unwrap();
    let cli_path = native.root.join("ares.cli.gcode");
    let cli = application::cli_command()
        .args(["slice", "-o"])
        .arg(&cli_path)
        .arg(native.root.join("input.3mf"))
        .output()
        .unwrap();
    fs::write(native.root.join("ares.cli.stderr"), &cli.stderr).unwrap();
    assert!(cli.status.success(), "CLI at {:?}", native.root);

    let api = brim_segments(std::str::from_utf8(&api).unwrap(), &J1);
    let cli = brim_segments(&fs::read_to_string(cli_path).unwrap(), &J1);
    fs::write(
        native.root.join("brim-crossings.json"),
        serde_json::to_vec(&json!({"native": reference, "api": api, "cli": cli})).unwrap(),
    )
    .unwrap();
    assert_eq!(
        (&api, &cli),
        (&reference, &reference),
        "API and CLI brim segments and footprint crossings by tool at {:?}",
        native.root,
    );
}

#[test]
fn empty_slots_keep_crossings_on_both_tools() {
    check("per-extruder-brim-empty-", None);
}

#[test]
fn first_slot_clips_only_first_tool_brim() {
    check("per-extruder-brim-first-", Some(0));
}

#[test]
fn second_slot_clips_only_second_tool_brim() {
    check("per-extruder-brim-second-", Some(1));
}
