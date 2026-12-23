#![cfg(target_os = "linux")]

//! A travel crossing a full-width collision band has no detour; Native keeps
//! the straight travel, slices on, and reports the processor path-conflict warning.

use std::{
    fs,
    process::{Command, Output},
};

use ares_core::{ConfigOverrides, GenerationMetadata, SlicerContext};
use serde_json::{Value, json};

use super::{TWO_CUBES, project_with_settings};
use crate::{
    artifacts,
    case_support::fifo_case,
    golden::compare_ordered_bytes_generator_only,
    native_wall_clock::result_comparison_bytes,
    orca_job_appdir,
    runner::{OrcaRunner, application},
};

const NO_DETOUR_VOLUME: &str = "0..250;0x140,255x140,255x150,0x150";
const WARNING: &str = "A G-code move intersects a collision volume for extruder 1. This may cause a printer collision.";

struct Run {
    output: Output,
    gcode: Vec<u8>,
    report: Vec<u8>,
    events: Vec<Value>,
}

fn project() -> Vec<u8> {
    project_with_settings(TWO_CUBES.archive, |settings| {
        settings.insert("bed_exclude_volume_mode".to_owned(), json!("shared"));
        settings.insert("bed_exclude_volumes".to_owned(), json!(NO_DETOUR_VOLUME));
    })
}

fn run_native(runner: &OrcaRunner, root: &std::path::Path, name: &str, project: &[u8]) -> Run {
    let input = root.join("input.3mf");
    fs::write(&input, project).unwrap();
    let cwd = root.join(name);
    let out = cwd.join("out");
    fs::create_dir_all(&out).unwrap();
    let fifo = cwd.join("progress.fifo");
    assert!(
        Command::new("mkfifo")
            .arg(&fifo)
            .status()
            .unwrap()
            .success()
    );
    let finish = fifo_case::start_progress_capture(fifo.clone());
    let appdir = orca_job_appdir::job_appdir(cwd.join("app"));
    let output = Command::new(runner.bin())
        .current_dir(&cwd)
        .env("ORCA_JOB_APPDIR", &appdir)
        .env("ORCA_250_JOB_APPDIR", &appdir)
        .args([
            "--slice",
            "0",
            "--outputdir",
            "out",
            "--pipe",
            "progress.fifo",
        ])
        .arg(&input)
        .output()
        .unwrap();
    let progress = finish();
    fs::write(cwd.join("progress.ndjson"), &progress).unwrap();
    finish_run(output, &out, &progress)
}

fn run_ares(root: &std::path::Path, project: &[u8]) -> Run {
    let input = root.join("ares-input.3mf");
    fs::write(&input, project).unwrap();
    let cwd = root.join("ares");
    let out = cwd.join("out");
    fs::create_dir_all(&out).unwrap();
    let fifo = cwd.join("progress.fifo");
    assert!(
        Command::new("mkfifo")
            .arg(&fifo)
            .status()
            .unwrap()
            .success()
    );
    let finish = fifo_case::start_progress_capture(fifo.clone());
    let output = Command::new(env!("CARGO_BIN_EXE_ares"))
        .current_dir(&cwd)
        .env_remove("ARES_PARITY_PROJECT_PRESET_CATALOG")
        .args([
            "--slice",
            "0",
            "--outputdir",
            "out",
            "--pipe",
            "progress.fifo",
        ])
        .arg(&input)
        .output()
        .unwrap();
    let progress = finish();
    fs::write(cwd.join("progress.ndjson"), &progress).unwrap();
    finish_run(output, &out, &progress)
}

fn finish_run(output: Output, out: &std::path::Path, progress: &[u8]) -> Run {
    fs::write(out.join("stdout"), &output.stdout).unwrap();
    fs::write(out.join("stderr"), &output.stderr).unwrap();
    let gcode = fs::read(out.join("plate_1.gcode")).unwrap_or_default();
    let report = fs::read(out.join("result.json")).unwrap_or_default();
    let events = String::from_utf8_lossy(progress)
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect();
    Run {
        output,
        gcode,
        report,
        events,
    }
}

#[test]
fn no_detour_keeps_original_travel_and_reports_conflict_like_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = tempfile::Builder::new()
        .prefix("exclusion-no-detour-")
        .tempdir_in(artifacts::root_from_env().unwrap())
        .unwrap()
        .keep();
    let project = project();
    let native = run_native(&runner, &root, "native", &project);
    let native_repeats: Vec<Run> = (1..=3)
        .map(|index| {
            run_native(
                &runner,
                &root,
                &format!("native-{index}"),
                project.as_slice(),
            )
        })
        .collect();
    let ares = run_ares(&root, &project);

    assert_eq!(native.output.status.code(), Some(0), "{root:?}");
    assert_eq!(
        ares.output.status.code(),
        native.output.status.code(),
        "exit code at {root:?}: {}",
        String::from_utf8_lossy(&ares.output.stderr)
    );
    assert_eq!(ares.output.stdout, native.output.stdout, "{root:?}");
    assert_eq!(ares.output.stderr, native.output.stderr, "{root:?}");
    assert!(!native.gcode.is_empty(), "{root:?}");
    assert_eq!(
        result_comparison_bytes(&ares.report),
        result_comparison_bytes(&native.report),
        "result.json at {root:?}"
    );
    compare_ordered_bytes_generator_only(&native.gcode, &ares.gcode)
        .unwrap_or_else(|error| panic!("complete G-code at {root:?}: {error}"));

    assert_eq!(
        ares.events
            .iter()
            .filter(|event| event.get("warning").and_then(Value::as_str) == Some(WARNING))
            .count(),
        1,
        "ares path-conflict warning at {root:?}: {:?}",
        ares.events
    );
    for run in native_repeats.iter().chain(std::iter::once(&native)) {
        for event in &run.events {
            if let Some(warning) = event.get("warning").and_then(Value::as_str) {
                assert_eq!(warning, WARNING, "native warning at {root:?}");
            }
        }
        let mut remaining = ares.events.iter();
        for native_event in &run.events {
            assert!(
                remaining.any(|candidate| fifo_case::record_matches(native_event, candidate)),
                "missing ordered record at {root:?}: native {native_event}"
            );
        }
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
        .unwrap_or_else(|error| panic!("public API at {root:?}: {error:?}"));
    compare_ordered_bytes_generator_only(&native.gcode, &api)
        .unwrap_or_else(|error| panic!("API complete G-code at {root:?}: {error}"));
    fs::write(root.join("ares.api.gcode"), &api).unwrap();
}
