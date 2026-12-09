use std::{
    fs::{self, File},
    path::Path,
    process::{Command, Output, Stdio},
};

use serde_json::{Value, json};

use super::{inventory, normalized_gcode, normalized_report};
use crate::{artifacts, runner::OrcaRunner};

const PROJECT: &[u8] =
    include_bytes!("../../../../../tests/parity/custom-gcode-overview/two-plates.3mf");
const WARNING_PROJECT: &[u8] = include_bytes!(
    "../../../../../tests/parity/spiral-vase-admission/two-object-by-object-apart.3mf"
);

#[test]
fn cli_saved_project_pipe_uses_selected_plate_index() {
    compare("2", &[2]);
}

#[test]
fn cli_saved_project_pipe_streams_all_plates_in_order() {
    compare("0", &[1, 2]);
}

fn compare(selection: &str, plates: &[u32]) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = tempfile::Builder::new()
        .prefix(&format!("saved-project-pipe-{selection}-"))
        .tempdir_in(artifacts::root_from_env().unwrap())
        .unwrap()
        .keep();
    let project = root.join("project.3mf");
    fs::write(&project, PROJECT).unwrap();
    let native_control = root.join("native-control");
    run(runner.bin(), &native_control, selection, &project, false);
    let native = (1..=3)
        .map(|run_id| {
            let cwd = root.join(format!("native-{run_id}"));
            let records = run(runner.bin(), &cwd, selection, &project, true);
            compare_artifacts(&native_control, &cwd, plates);
            records
        })
        .collect::<Vec<_>>();

    let ares_bin = Path::new(env!("CARGO_BIN_EXE_ares"));
    let ares_control = root.join("ares-control");
    run(ares_bin, &ares_control, selection, &project, false);
    let ares = root.join("ares");
    let records = run(ares_bin, &ares, selection, &project, true);
    compare_artifacts(&native_control, &ares_control, plates);
    compare_artifacts(&ares_control, &ares, plates);

    let terminal = json!({"message":"All done, Success","plate_count":plates.len(),
        "plate_index":0,"plate_percent":100,"total_percent":100});
    assert_eq!(records.last(), Some(&terminal), "{root:?}");
    let starts = records
        .iter()
        .filter(|record| record["message"] == "Slicing begins")
        .map(|record| record["plate_index"].as_u64().unwrap() as u32)
        .collect::<Vec<_>>();
    assert_eq!(starts, plates, "{root:?}");
    let finishes = records
        .iter()
        .filter(|record| record["message"] == "Slicing finished")
        .map(|record| record["plate_index"].as_u64().unwrap() as u32)
        .collect::<Vec<_>>();
    assert_eq!(finishes, plates, "{root:?}");
    for native_records in native {
        assert_eq!(native_records.last(), records.last(), "{root:?}");
        let mut remaining = records.iter();
        for record in native_records {
            assert!(
                remaining.any(|candidate| *candidate == record),
                "missing ordered record {record} at {root:?}"
            );
        }
    }
}

#[test]
fn cli_saved_project_pipe_streams_noncritical_warning() {
    compare_warning(false, 0);
}

#[test]
fn cli_saved_project_pipe_streams_warning_before_strict_failure() {
    compare_warning(true, 156);
}

fn compare_warning(strict: bool, expected_exit: i32) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = tempfile::Builder::new()
        .prefix(if strict {
            "saved-project-pipe-warning-strict-"
        } else {
            "saved-project-pipe-warning-"
        })
        .tempdir_in(artifacts::root_from_env().unwrap())
        .unwrap()
        .keep();
    let project = root.join("warning.3mf");
    fs::write(&project, WARNING_PROJECT).unwrap();
    let native_control = root.join("native-control");
    let native_cwd = root.join("native");
    let ares_control = root.join("ares-control");
    let ares_cwd = root.join("ares");
    let ares_bin = Path::new(env!("CARGO_BIN_EXE_ares"));
    let run = |bin, cwd, pipe| run_case(bin, cwd, "1", &project, (pipe, strict, expected_exit));
    run(runner.bin(), &native_control, false);
    let native = run(runner.bin(), &native_cwd, true);
    run(ares_bin, &ares_control, false);
    let ares = run(ares_bin, &ares_cwd, true);

    let report: Value =
        serde_json::from_slice(&fs::read(native_control.join("out/result.json")).unwrap()).unwrap();
    let warnings = report["warnings"].as_array().unwrap();
    let warning = warnings
        .iter()
        .find(|record| record["class"] == "slicing_warning_non_critical")
        .unwrap();
    let warning_text = warning["text"]
        .as_str()
        .filter(|text| !text.is_empty())
        .unwrap();
    let expected_warning = json!({"plate_count":1,"plate_index":1,"plate_percent":50,"total_percent":48,"warning":warning_text});
    assert_eq!(
        ares.iter()
            .filter(|record| record.get("warning").is_some())
            .collect::<Vec<_>>(),
        [&expected_warning],
        "{root:?}"
    );
    if !strict {
        let terminal = json!({"message":"All done, Success","plate_count":1,"plate_index":0,"plate_percent":100,"total_percent":100});
        assert_eq!(ares.last(), Some(&terminal), "{root:?}");
        assert_eq!(native.last(), Some(&terminal), "{root:?}");
        compare_artifacts(&native_control, &native_cwd, &[1]);
        compare_artifacts(&ares_control, &ares_cwd, &[1]);
    } else {
        for record in native.iter().chain(&ares) {
            assert_ne!(record["message"], "All done, Success", "{root:?}");
        }
        for case in [&native_control, &native_cwd, &ares_control, &ares_cwd] {
            assert_eq!(inventory(&case.join("out")), ["result.json"], "{case:?}");
        }
    }
    let mut remaining = ares.iter();
    for record in native {
        assert!(
            remaining.any(|candidate| *candidate == record),
            "missing ordered record {record} at {root:?}"
        );
    }
    let expected_report = normalized_report(&native_control.join("out"));
    for case in [&native_cwd, &ares_control, &ares_cwd] {
        assert_eq!(
            normalized_report(&case.join("out")),
            expected_report,
            "{case:?}"
        );
    }
}

fn run(bin: &Path, cwd: &Path, selection: &str, project: &Path, pipe: bool) -> Vec<Value> {
    run_case(bin, cwd, selection, project, (pipe, false, 0))
}

fn run_case(
    bin: &Path,
    cwd: &Path,
    selection: &str,
    project: &Path,
    (pipe, strict, expected_exit): (bool, bool, i32),
) -> Vec<Value> {
    fs::create_dir(cwd).unwrap();
    fs::create_dir(cwd.join("out")).unwrap();
    let mut command = Command::new("timeout");
    command
        .arg("90s")
        .arg(bin)
        .current_dir(cwd)
        .env("ORCA_JOB_APPDIR", cwd.join("app"))
        .env("ORCA_250_JOB_APPDIR", cwd.join("app"))
        .args(["--slice", selection, "--outputdir", "out"]);
    let progress = cwd.join("progress.ndjson");
    let reader = pipe.then(|| {
        let fifo = cwd.join("progress.fifo");
        assert!(
            Command::new("mkfifo")
                .arg(&fifo)
                .status()
                .unwrap()
                .success()
        );
        command.arg("--pipe").arg(&fifo);
        Command::new("timeout")
            .args(["30s", "cat"])
            .arg(fifo)
            .stdout(Stdio::from(File::create(&progress).unwrap()))
            .spawn()
            .unwrap()
    });
    if strict {
        command.arg("--strict");
    }
    command.arg(project);
    fs::write(cwd.join("argv"), format!("{command:?}\n")).unwrap();
    let output = command.output().unwrap();
    save_output(cwd, &output);
    if let Some(mut reader) = reader {
        let status = reader.wait().unwrap();
        fs::write(cwd.join("reader-exit"), format!("{:?}\n", status.code())).unwrap();
        fs::remove_file(cwd.join("progress.fifo")).unwrap();
        assert!(
            output.status.code() != Some(expected_exit) || status.success(),
            "FIFO reader at {cwd:?}: {status}"
        );
    }
    assert_eq!(
        output.status.code(),
        Some(expected_exit),
        "{cwd:?}: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    if !pipe {
        return Vec::new();
    }
    let data = fs::read_to_string(progress).unwrap();
    assert!(data.ends_with('\n'), "incomplete NDJSON at {cwd:?}");
    data.lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect()
}

fn save_output(cwd: &Path, output: &Output) {
    fs::write(cwd.join("exit"), format!("{:?}\n", output.status.code())).unwrap();
    fs::write(cwd.join("stdout"), &output.stdout).unwrap();
    fs::write(cwd.join("stderr"), &output.stderr).unwrap();
}

fn compare_artifacts(expected: &Path, actual: &Path, plates: &[u32]) {
    let expected = expected.join("out");
    let actual = actual.join("out");
    let names = plates
        .iter()
        .map(|plate| format!("plate_{plate}.gcode"))
        .chain(["result.json".to_owned()])
        .collect::<Vec<_>>();
    assert_eq!(inventory(&expected), names, "{expected:?}");
    assert_eq!(inventory(&actual), names, "{actual:?}");
    assert_eq!(
        normalized_report(&expected),
        normalized_report(&actual),
        "{actual:?}"
    );
    for name in &names[..plates.len()] {
        assert!(
            normalized_gcode(&expected.join(name)) == normalized_gcode(&actual.join(name)),
            "G-code differs for {name} at {actual:?}"
        );
    }
}
