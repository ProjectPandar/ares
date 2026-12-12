use std::{fs, path::Path};

use serde_json::{Value, json};

use super::{ADVISORY, BANNER, LOG, ares_bin, artifacts_root, compare_slice_artifacts, fixture};
use crate::{
    OrcaRunner,
    case_support::{cli_inventory, fifo_case},
    golden::GeneratorKind,
    native_wall_clock::result_comparison_bytes,
};

#[test]
fn fifo_validation_advisory_replaces_plate_start() {
    compare_fifo(&fixture("auto_brim", ["2", "0", "0"], true), "1", &[true]);
}

#[test]
fn fifo_outer_brim_preserves_ordinary_plate_start() {
    compare_fifo(&fixture("outer_only", ["2", "0", "0"], true), "1", &[false]);
}

#[test]
fn all_plates_fifo_streams_advisory_on_second_plate() {
    compare_fifo(
        include_bytes!(
            "../../../../../../tests/parity/belt-brim-fallback/auto-brim-on-second-plate.3mf"
        ),
        "0",
        &[false, true],
    );
}

#[test]
fn all_plates_fifo_does_not_carry_advisory_to_clean_plate() {
    compare_fifo(
        include_bytes!(
            "../../../../../../tests/parity/belt-brim-fallback/auto-brim-on-first-plate.3mf"
        ),
        "0",
        &[true, false],
    );
}

#[test]
fn all_plates_fifo_streams_separate_advisories_for_both_plates() {
    compare_fifo(
        include_bytes!(
            "../../../../../../tests/parity/belt-brim-fallback/auto-brim-on-both-plates.3mf"
        ),
        "0",
        &[true, true],
    );
}

fn compare_fifo(input: &[u8], selection: &str, advisories: &[bool]) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = artifacts_root();
    let project = root.join("input.3mf");
    fs::write(&project, input).unwrap();
    let args = [
        "--debug",
        "2",
        "--logfile",
        LOG,
        "--slice",
        selection,
        "--outputdir",
        "out",
    ];
    let run = |bin, cwd, pipe| fifo_case::run(bin, cwd, &project, &args, (pipe, 0));
    let native_control = root.join("native-control");
    let native_dir = root.join("native-fifo");
    let ares_control = root.join("ares-control");
    let ares_dir = root.join("ares-fifo");
    run(runner.bin(), &native_control, false);
    let native = run(runner.bin(), &native_dir, true);
    check_fifo_artifacts(
        &native_control,
        &native_dir,
        &GeneratorKind::Orca,
        advisories,
    );
    run(ares_bin(), &ares_control, false);
    let ares = run(ares_bin(), &ares_dir, true);
    check_fifo_artifacts(&ares_control, &ares_dir, &GeneratorKind::Ares, advisories);
    let report =
        |dir: &Path| result_comparison_bytes(&fs::read(dir.join("out/result.json")).unwrap());
    assert_eq!(report(&native_control), report(&ares_control), "{root:?}");
    assert_plate_starts(&ares, advisories, &root);

    let terminal = json!({"message":"All done, Success","plate_count":advisories.len(),"plate_index":0,"plate_percent":100,"total_percent":100});
    assert_eq!(native.last(), Some(&terminal), "{root:?}");
    assert_eq!(ares.last(), Some(&terminal), "{root:?}");
    // OrcaSlicer.cpp:7241 publishes the finished update on the last plate,
    // :7298 resets plate info to plate zero (progress reset at :306), and
    // :8114 publishes All done. Native's callback thread samples the
    // shared fields when it wakes, so its final finished record is either
    // (last plate, 100) or the reset (0, 0); accept exactly those two
    // variants for that record. Ares writes synchronously and always
    // emits (last plate, 100), enforced by the exact-match arm.
    let final_finished = native
        .iter()
        .rposition(|record| record["message"] == "Slicing finished");
    let mut remaining = ares.iter();
    for (index, record) in native.iter().enumerate() {
        let matched = remaining.any(|candidate| {
            *candidate == *record
                || (Some(index) == final_finished && reset_finished(record, candidate))
        });
        assert!(matched, "missing ordered record {record} at {root:?}");
    }
}

fn assert_plate_starts(records: &[Value], advisories: &[bool], root: &Path) {
    let count = advisories.len();
    let mut starts = Vec::new();
    for (offset, &advisory) in advisories.iter().enumerate() {
        let plate = offset + 1;
        let total = 3 + 90 * offset / count;
        let start = if advisory {
            json!({"plate_count":count,"plate_index":plate,"plate_percent":0,"total_percent":total,"warning":ADVISORY})
        } else {
            json!({"message":"Slicing begins","plate_count":count,"plate_index":plate,"plate_percent":4,"total_percent":total + 36 / (10 * count)})
        };
        let first = records
            .iter()
            .position(|record| record["plate_index"] == plate)
            .unwrap();
        assert_eq!(records[first], start, "{root:?}");
        assert_eq!(records[first + 1]["message"], "Slicing mesh", "{root:?}");
        starts.push(start);
    }
    let actual: Vec<_> = records
        .iter()
        .filter(|record| record.get("warning").is_some() || record["message"] == "Slicing begins")
        .collect();
    assert_eq!(actual, starts.iter().collect::<Vec<_>>(), "{root:?}");
}

fn check_fifo_artifacts(
    control: &Path,
    pipe: &Path,
    generator: &GeneratorKind,
    advisories: &[bool],
) {
    let count = advisories.len();
    let diagnostics = advisories.iter().filter(|&&advisory| advisory).count();
    let passes = if count > 1 && matches!(generator, GeneratorKind::Orca) {
        2
    } else {
        1
    };
    let expected_log = format!(
        "{BANNER}{}",
        format!("got warnings: {ADVISORY}\n").repeat(diagnostics * passes)
    );
    let files: Vec<_> = (1..=count)
        .map(|plate| format!("plate_{plate}.gcode"))
        .chain(["result.json".to_owned()])
        .collect();
    for case in [control, pipe] {
        assert_eq!(cli_inventory(&case.join("out")), files, "{case:?}");
        assert_eq!(
            fs::read_to_string(case.join(LOG)).unwrap(),
            expected_log,
            "{case:?}"
        );
        let report: Value =
            serde_json::from_slice(&fs::read(case.join("out/result.json")).unwrap()).unwrap();
        assert_eq!(report["warnings"], json!([]), "{case:?}");
        let plates = report["sliced_plates"].as_array().unwrap();
        assert_eq!(plates.len(), count, "{case:?}");
        for (index, plate) in plates.iter().enumerate() {
            assert_eq!(plate["id"], index + 1, "{case:?}");
            assert_eq!(plate["warning_message"], "", "{case:?}");
        }
    }
    for file in ["stdout", "stderr"] {
        assert_eq!(
            fs::read(control.join(file)).unwrap(),
            fs::read(pipe.join(file)).unwrap(),
            "{file} at {pipe:?}"
        );
    }
    compare_slice_artifacts(control, pipe, generator, count);
}

/// The reset variant of Native's final finished record (see the
/// OrcaSlicer.cpp:7241/:7298/:8114 note in `compare_fifo`): plate fields
/// reset to zero, everything else equal to the Ares (last plate, 100)
/// record it must still match.
fn reset_finished(native: &Value, ares: &Value) -> bool {
    native["message"] == "Slicing finished"
        && native["plate_index"] == 0
        && native["plate_percent"] == 0
        && ares["message"] == "Slicing finished"
        && ares["plate_count"] == native["plate_count"]
        && ares["total_percent"] == native["total_percent"]
        && ares["plate_percent"] == 100
        && ares["plate_index"] == ares["plate_count"]
}
