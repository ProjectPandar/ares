//! `GCode.cpp:3059-3079`: check on-bed mass after the retained export.
#![cfg(target_os = "linux")]

use super::mass_aware_y_acceleration::a2l_project;
use crate::{
    OrcaRunner, artifacts, cli_retained_exit, golden,
    runner::{application, native_api_cli::NativeCase},
};
use ares_core::{ConfigOverrides, GenerationMetadata, SliceError, SlicerContext};
use serde_json::json;
use std::fs;

#[tokio::test]
async fn overweight_plate_rejects_but_retains_the_complete_export() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let project = a2l_project(&runner, "a2l-overweight", |settings| {
        settings.insert("machine_max_printed_mass".into(), json!("0.01"));
    });
    let dir = tempfile::Builder::new()
        .prefix("a2l-mass-rejection-")
        .tempdir_in(artifacts::root_from_env().unwrap())
        .unwrap()
        .keep();
    let input = dir.join("input.3mf");
    fs::write(&input, &project).unwrap();
    cli_retained_exit::run_cli(&input, false, &dir);

    let result = application::slice_project_plate_validated(
        &project,
        GenerationMetadata::deterministic(2026, 8, 27, 0, 0, 0),
        None,
        &ConfigOverrides::default(),
        SlicerContext::new(0),
    )
    .await;
    let Err(SliceError::ToolpathOutsidePrintableArea {
        error_code, gcode, ..
    }) = result
    else {
        panic!("overweight plate must return the typed export error: {dir:?}");
    };
    assert_eq!(u32::from(error_code), 1 << 11);
    fs::write(dir.join("ares.api.gcode"), &gcode).unwrap();
    let native = fs::read(dir.join("native.gcode")).unwrap();
    golden::compare_ordered_bytes_generator_only(&native, &gcode).unwrap();
}

#[test]
fn filament_flushed_off_the_bed_is_not_counted_against_the_limit() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let label = "a2l-off-bed-flush";
    let project = a2l_project(&runner, label, |settings| {
        let purge = "G1 E40 F480\n".repeat(15);
        let end = settings["machine_end_gcode"].as_str().unwrap();
        settings.insert(
            "machine_end_gcode".into(),
            json!(format!(
                "M83\nT0 H-1\n; FLUSH_START\n{purge}; FLUSH_END\n{end}"
            )),
        );
        settings.insert("machine_max_printed_mass".into(), json!("1.5"));
    });
    let native = NativeCase::slice(&runner, &project, &format!("{label}-"));
    assert!(
        native
            .native
            .contains("T0 H-1\n; FLUSH_START\nG1 E40 F480\n")
    );
    let gross_mass: f64 = native
        .native
        .lines()
        .find_map(|line| line.strip_prefix("; filament used [g] = "))
        .unwrap()
        .parse()
        .unwrap();
    assert!(gross_mass > 1.5, "gross mass must exceed the threshold");
    native.compare(GenerationMetadata::deterministic(2026, 8, 27, 0, 0, 0));
}
