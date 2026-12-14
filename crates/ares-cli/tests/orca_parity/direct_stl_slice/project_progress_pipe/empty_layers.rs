use std::{fs, path::Path};

use serde_json::{Value, json};

use super::{compare_artifacts, inventory};
use crate::{
    artifacts, case_support::fifo_case, native_wall_clock::result_comparison_bytes,
    runner::OrcaRunner,
};

const PROJECT: &[u8] =
    include_bytes!("../../../../../../tests/parity/mesh-edge-pairing/odd-rotated.3mf");
const LOG: &str = "diagnostics.log";
const WARNING: &str = "The object has empty layers between 0.4 and 1.8 and can’t be printed.\n\
    Object: cube10.stl\n\
    Parts of the object at these heights may be too thin or the object may have a faulty mesh.";

#[test]
fn cli_selected_pipe_exports_with_empty_layer_warning() {
    compare("1", true);
}

#[test]
fn cli_all_plates_pipe_exports_with_empty_layer_warning() {
    compare("0", true);
}

#[test]
fn cli_selected_pipe_still_rejects_checked_empty_layers() {
    compare("1", false);
}

#[test]
fn cli_all_plates_pipe_still_rejects_checked_empty_layers() {
    compare("0", false);
}

fn compare(selection: &str, no_check: bool) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = tempfile::Builder::new()
        .prefix("pipe-empty-layer-export-")
        .tempdir_in(artifacts::root_from_env().unwrap())
        .unwrap()
        .keep();
    let project = root.join("odd-rotated.3mf");
    fs::write(&project, PROJECT).unwrap();
    let mut args = vec!["--debug", "2", "--logfile", LOG];
    if no_check {
        args.push("--no-check");
    }
    args.extend(["--slice", selection, "--outputdir", "out"]);
    let exit = if no_check { 0 } else { 156 };
    let run = |bin, cwd, pipe| fifo_case::run(bin, cwd, &project, &args, (pipe, exit));
    let native_control = root.join("native-control");
    let native_cwd = root.join("native-fifo");
    let ares_control = root.join("ares-control");
    let ares_cwd = root.join("ares-fifo");
    let ares_bin = Path::new(env!("CARGO_BIN_EXE_ares"));
    run(runner.bin(), &native_control, false);
    let native = run(runner.bin(), &native_cwd, true);
    compare_outputs(&native_control, &native_cwd, no_check);
    compare_stdio(&native_control, &native_cwd);

    run(ares_bin, &ares_control, false);
    compare_outputs(&native_control, &ares_control, no_check);
    let ares = run(ares_bin, &ares_cwd, true);
    compare_outputs(&ares_control, &ares_cwd, no_check);
    compare_stdio(&ares_control, &ares_cwd);
    check_streams(&native, &ares, no_check, &root);
}

fn compare_outputs(expected: &Path, actual: &Path, no_check: bool) {
    if no_check {
        compare_artifacts(expected, actual, &[1]);
    } else {
        assert_eq!(
            inventory(&actual.join("out")),
            ["result.json"],
            "{actual:?}"
        );
    }
    let report_bytes = |dir: &Path| fs::read(dir.join("out/result.json")).unwrap();
    let bytes = report_bytes(actual);
    assert_eq!(
        result_comparison_bytes(&bytes),
        result_comparison_bytes(&report_bytes(expected)),
        "{actual:?}"
    );
    let report: Value = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(
        report["return_code"],
        if no_check { 0 } else { -100 },
        "{actual:?}"
    );
    let plates = report["sliced_plates"].as_array().unwrap();
    assert_eq!(plates.len(), 1, "{actual:?}");
    assert_eq!(plates[0]["id"], 1, "{actual:?}");
    assert_eq!(
        plates[0]["triangle_count"],
        if no_check { 13 } else { 0 },
        "{actual:?}"
    );
    assert_eq!(plates[0]["warning_message"], WARNING, "{actual:?}");
    assert_eq!(
        report["warnings"].as_array().unwrap().len(),
        usize::from(!no_check),
        "{actual:?}"
    );
    let log = fs::read_to_string(actual.join(LOG)).unwrap();
    let diagnostic = format!(
        "plate 1: found slicing warnings: {WARNING}, no_check={}\n",
        u8::from(no_check)
    );
    assert_eq!(log.matches(&diagnostic).count(), 1, "{actual:?}");
}

fn compare_stdio(control: &Path, pipe: &Path) {
    for file in ["stdout", "stderr"] {
        assert_eq!(
            fs::read(control.join(file)).unwrap(),
            fs::read(pipe.join(file)).unwrap(),
            "{file} at {pipe:?}"
        );
    }
}

fn check_streams(native: &[Value], ares: &[Value], no_check: bool, root: &Path) {
    let status = |message, plate_index, plate_percent, total_percent| json!({"message":message,"plate_count":1,"plate_index":plate_index,"plate_percent":plate_percent,"total_percent":total_percent});
    let warning = |plate_percent, total_percent| json!({"plate_count":1,"plate_index":1,"plate_percent":plate_percent,"total_percent":total_percent,"warning":WARNING});
    let mut expected = vec![[
        status("Detect overhangs for auto-lift", 1, 71, 66),
        warning(71, 66),
    ]];
    let terminal = if no_check {
        expected.push([status("Generating G-code", 1, 80, 75), warning(80, 75)]);
        assert_eq!(
            ares.iter()
                .filter(|record| record.get("warning").is_some())
                .count(),
            2,
            "{root:?}"
        );
        assert_eq!(
            ares.get(ares.len() - 2),
            Some(&status("Slicing finished", 1, 100, 93)),
            "{root:?}"
        );
        status("All done, Success", 0, 100, 100)
    } else {
        assert!(
            ares.iter()
                .all(|r| r["plate_percent"].as_i64().unwrap() <= 75),
            "{root:?}"
        );
        status("Optimizing toolpath", 1, 75, 70)
    };
    assert_eq!(
        ares.windows(2)
            .filter(|pair| pair[1]["warning"] == WARNING)
            .collect::<Vec<_>>(),
        expected
            .iter()
            .map(<[Value; 2]>::as_slice)
            .collect::<Vec<_>>(),
        "missing or misplaced empty-layer warning at {root:?}"
    );
    assert_eq!(native.last(), Some(&terminal), "{root:?}");
    assert_eq!(ares.last(), Some(&terminal), "{root:?}");
    let mut remaining = ares.iter();
    for record in native {
        assert!(
            remaining.any(|candidate| fifo_case::record_matches(record, candidate)),
            "missing ordered record {record} at {root:?}"
        );
    }
}
