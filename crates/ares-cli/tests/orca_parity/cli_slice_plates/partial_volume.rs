use std::{ffi::OsString, fs, path::Path};

use super::super::cli_no_check::{inventory, run};
use super::{compare, outputs};
use crate::runner::{OrcaRunner, application, repo_root};
use ares_core::{ConfigOverrides, GenerationMetadata, SlicerContext};

const NOTCH: &str = "direct-stl-allow-rotations/notched-90.stl";
const NECK: &str = "arachne/neck.stl";
const FAR: &str = "stl-closed-import-repair/float-volume.stl";
const MIXED: &[&str] = &[NOTCH, NECK];
const KEEP: &[&str] = &["--arrange", "0"];
const LIMIT: &[&str] = &["--mtcpp", "1"];

#[test]
fn mixed_stls_stop_before_exporting_the_inside_part() {
    raw(Kobra, MIXED, &[], "0", -52);
}

#[test]
fn explicit_plate_rejects_the_same_mixed_pair() {
    raw(Kobra, MIXED, &[], "1", -52);
}

#[test]
fn circular_bed_reverses_which_part_crosses_the_boundary() {
    raw(Q5, MIXED, KEEP, "1", -52);
}

#[test]
fn hexagonal_bed_rejects_the_crossing_cube() {
    raw(
        Delta,
        &[NECK, "cli-explicit-machine-limits/cube10.stl"],
        KEEP,
        "0",
        -52,
    );
}

#[test]
fn multiple_crossings_report_the_first_object() {
    raw(Mk4, &[NOTCH, "cube10.stl", NECK], KEEP, "0", -52);
}

#[test]
fn fully_outside_instance_does_not_hide_a_crossing() {
    raw(Mk4, &[NOTCH, FAR, NECK], KEEP, "0", -52);
}

#[test]
fn fully_outside_instance_leaves_the_inside_print_unchanged() {
    raw(Mk4, &[NOTCH, FAR], KEEP, "0", 0);
}

#[test]
fn earlier_inside_instance_exceeds_the_triangle_limit_first() {
    raw(Kobra, MIXED, LIMIT, "0", -59);
}

#[test]
fn earlier_crossing_precedes_the_triangle_limit() {
    raw(Kobra, &[NECK, NOTCH], LIMIT, "0", -52);
}

#[test]
fn skipping_unrelated_id_keeps_the_crossing() {
    raw(Kobra, MIXED, &["--skip-objects", "1"], "0", -52);
}

#[test]
fn crossing_honors_the_log_destination() {
    raw(Kobra, MIXED, &["--logfile", "check.log"], "0", -52);
}

#[test]
fn fatal_only_logging_suppresses_the_boundary_line() {
    raw(Kobra, MIXED, &["--debug", "0"], "0", -52);
}

#[test]
fn zero_inside_takes_precedence_over_multiple_crossings() {
    raw(Mk4, &["cube10.stl", NECK], KEEP, "0", -50);
}

#[test]
fn crossing_alone_keeps_the_single_object_arrangement_hint() {
    raw(Kobra, &[NECK], &[], "0", -50);
}

#[test]
fn unarranged_single_stl_logs_the_empty_volume() {
    raw(Kobra, &[NECK], KEEP, "0", -50);
}

#[test]
fn binary_stl_outside_the_bed_logs_the_empty_volume() {
    raw(Mk4, &[FAR], KEEP, "0", -50);
}

#[test]
fn zero_inside_honors_the_log_destination() {
    raw(Kobra, &[NECK], &["--logfile", "check.log"], "0", -50);
}

#[test]
fn saved_pair_stops_the_all_plate_request() {
    saved(Stls(MIXED), "0", -52);
}

#[test]
fn saved_pair_stops_the_selected_plate() {
    saved(Stls(MIXED), "1", -52);
}

#[test]
fn saved_crossing_alone_has_no_inside_instance() {
    saved(Stls(&[NECK]), "1", -50);
}

#[test]
fn empty_first_plate_logs_the_pre_apply_error() {
    saved(Project("validation/cli-exit/empty-plate.3mf"), "0", -50);
}

#[test]
fn later_crossing_stops_all_plates_before_export() {
    saved(Project(SECOND), "0", -52);
}

#[test]
fn selecting_the_first_plate_ignores_the_later_crossing() {
    saved(Project(SECOND), "1", 0);
}

#[test]
fn selecting_only_the_second_plate_reports_its_crossing() {
    saved(Project(SECOND), "2", -52);
}

#[test]
fn nonprintable_crossing_stops_all_plates() {
    saved(Project(DISABLED), "0", -52);
}

#[test]
fn nonprintable_crossing_stops_the_selected_plate() {
    saved(Project(DISABLED), "1", -52);
}

#[test]
fn resaved_missing_record_restores_the_crossing() {
    saved(Project(MISSING), "0", -52);
}

#[test]
fn selected_plate_retains_the_restored_crossing() {
    saved(Project(MISSING), "1", -52);
}

#[test]
fn outside_part_allows_all_plates_to_slice() {
    saved(Project(OUTSIDE), "0", 0);
}

#[test]
fn selected_plate_ignores_the_fully_outside_part() {
    saved(Project(OUTSIDE), "1", 0);
}

#[test]
fn nonprintable_inside_part_passes_the_initial_volume_count() {
    after_apply("0");
}

#[test]
fn selected_nonprintable_inside_part_passes_the_initial_volume_count() {
    after_apply("1");
}

#[test]
fn project_api_rejects_the_crossing_on_the_first_plate() {
    api(None, MIXED, -52);
}

#[test]
fn project_api_rejects_the_crossing_on_an_explicit_plate() {
    api(Some(1), &[NECK, NOTCH], -52);
}

#[test]
fn project_api_accepts_the_inside_part_alone() {
    api(Some(1), &[NOTCH], 0);
}

const SECOND: &str = "partial-volume/second-plate.3mf";
const DISABLED: &str = "partial-volume/nonprintable-crossing.3mf";
const MISSING: &str = "partial-volume/missing-record.3mf";
const OUTSIDE: &str = "partial-volume/fully-outside.3mf";

enum Machine {
    Kobra,
    Mk4,
    Q5,
    Delta,
}
use Machine::*;

enum Source<'a> {
    Stls(&'a [&'a str]),
    Project(&'a str),
}
use Source::*;

fn raw(machine: Machine, files: &[&str], options: &[&str], selection: &str, code: i32) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let mut args = settings(machine);
    args.extend(options.iter().map(OsString::from));
    args.extend(files.iter().map(|file| fixture(file)));
    verify(&runner, args, selection, code);
}

fn saved(source: Source<'_>, selection: &str, code: i32) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let path = resave(&runner, source);
    verify(&runner, vec![path], selection, code);
}

fn fixture(file: &str) -> OsString {
    repo_root().join("tests/parity").join(file).into_os_string()
}

fn settings(machine: Machine) -> Vec<OsString> {
    let (vendor, printer, process, filament) = match machine {
        Kobra => (
            "Anycubic",
            "Anycubic Kobra 3 0.4 nozzle",
            "0.16mm Optimal @Anycubic Kobra 3 0.4 nozzle",
            "Anycubic PLA @Anycubic Kobra 3 0.4 nozzle",
        ),
        Mk4 => (
            "Prusa",
            "Prusa MK4 0.4 nozzle",
            "0.20mm Standard @MK4",
            "Generic PLA @Prusa MK4",
        ),
        Q5 => (
            "FLSun",
            "FLSun Q5 0.4 nozzle",
            "0.20mm Standard @FLSun Q5",
            "Generic PLA @FLSun",
        ),
        Delta => (
            "DeltaMaker",
            "DeltaMaker 2 0.35 nozzle",
            "0.18mm Standard @DeltaMaker",
            "DeltaMaker Brand PLA",
        ),
    };
    let profiles = repo_root()
        .join("OrcaSlicer/resources/profiles")
        .join(vendor);
    let path = |kind: &str, name: &str| profiles.join(kind).join(format!("{name}.json"));
    let machine = path("machine", printer);
    let process = path("process", process);
    vec![
        "--load-settings".into(),
        format!("{};{}", machine.display(), process.display()).into(),
        "--load-filaments".into(),
        path("filament", filament).into_os_string(),
    ]
}

fn resave(runner: &OrcaRunner, source: Source<'_>) -> OsString {
    let root = runner.work_dir().join("partial-volume");
    let path = root.join("saved.3mf").into_os_string();
    let mut args = vec!["--export-3mf".into(), path.clone()];
    match source {
        Project(file) => args.push(fixture(file)),
        Stls(files) => {
            args.extend(settings(Kobra));
            args.extend(files.iter().map(|file| fixture(file)));
        }
    }
    let result = run(runner.bin(), &root, "resave", &args);
    assert!(result.status.success(), "{root:?}: {result:?}");
    path
}

fn verify(runner: &OrcaRunner, mut args: Vec<OsString>, selection: &str, code: i32) {
    let root = runner.work_dir().join("partial-volume");
    args.extend(["--slice", selection, "--outputdir", "out"].map(OsString::from));
    let native = run(runner.bin(), &root, "native", &args);
    let actual = run(Path::new(env!("CARGO_BIN_EXE_ares")), &root, "ares", &args);
    fs::write(root.join("argv.json"), serde_json::to_vec(&args).unwrap()).unwrap();
    let expected_dir = root.join("native/cwd");
    let actual_dir = root.join("ares/cwd");
    let names: &[&str] = if code == 0 { &["plate_1.gcode"] } else { &[] };
    let expected = outputs(&expected_dir, true, names);
    let report: serde_json::Value = serde_json::from_slice(&expected.1).unwrap();
    assert_eq!(report["return_code"], code, "{root:?}");
    assert_eq!(native.status.code(), Some(code.rem_euclid(256)), "{root:?}");
    assert_eq!(actual.status.code(), native.status.code(), "{root:?}");
    assert_eq!(actual.stderr, native.stderr, "{root:?}");
    assert_eq!(inventory(&actual_dir), inventory(&expected_dir), "{root:?}");
    for log in ["00000.log", "check.log"] {
        if expected_dir.join(log).exists() {
            assert_eq!(
                fs::read(actual_dir.join(log)).unwrap(),
                fs::read(expected_dir.join(log)).unwrap(),
                "{root:?}"
            );
        }
    }
    compare(&expected, &outputs(&actual_dir, true, names), false, &root);
}

fn after_apply(selection: &str) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = runner.work_dir().join("partial-volume");
    let path = resave(&runner, Project("partial-volume/nonprintable-inside.3mf"));
    let mut args = ["--slice", selection, "--outputdir", "out"]
        .map(OsString::from)
        .to_vec();
    args.push(path);
    let native = run(runner.bin(), &root, "native", &args);
    let actual = run(Path::new(env!("CARGO_BIN_EXE_ares")), &root, "ares", &args);
    assert_eq!(native.status.code(), Some(206));
    assert_eq!(actual.status.code(), native.status.code());
    let log = fs::read_to_string(root.join("native/cwd/00000.log")).unwrap();
    assert!(log.contains("after apply."));
    // The after-apply diagnostic is separate from the zero-inside check.
    let log = root.join("ares/cwd/00000.log");
    if log.exists() {
        assert!(!fs::read_to_string(log).unwrap().contains("before apply."));
    }
}

fn api(plate: Option<u32>, files: &[&str], code: i32) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = runner.work_dir().join("partial-volume");
    let file = resave(&runner, Stls(files));
    let input = fs::read(&file).unwrap();
    let selection = if plate.is_some() { "1" } else { "0" };
    let mut args = ["--slice", selection, "--outputdir", "out"]
        .map(OsString::from)
        .to_vec();
    args.push(file);
    let result = run(runner.bin(), &root, "native", &args);
    assert_eq!(result.status.code(), Some(code.rem_euclid(256)));
    let out = root.join("native/cwd/out");
    let report: serde_json::Value =
        serde_json::from_slice(&fs::read(out.join("result.json")).unwrap()).unwrap();
    let rt = tokio::runtime::Builder::new_current_thread()
        .build()
        .unwrap();
    let options = ConfigOverrides::default();
    for validated in [false, true] {
        let metadata = GenerationMetadata::default();
        let ctx = SlicerContext::new(0);
        let actual = if validated {
            rt.block_on(application::slice_project_plate_validated(
                &input, metadata, plate, &options, ctx,
            ))
        } else {
            rt.block_on(application::slice_project_plate(
                &input, metadata, plate, &options, ctx,
            ))
        };
        match actual {
            Ok(data) => {
                fs::write(root.join(format!("api-{validated}.gcode")), &data).unwrap();
                assert_eq!(code, 0, "{root:?}");
                super::compare_ordered_bytes_generator_only(
                    &fs::read(out.join("plate_1.gcode")).unwrap(),
                    &data,
                )
                .unwrap();
            }
            Err(err) => {
                fs::write(root.join(format!("api-{validated}.txt")), err.to_string()).unwrap();
                assert_eq!(code, -52);
                assert_eq!(report["error_string"], err.to_string(), "{root:?}");
            }
        }
    }
}
