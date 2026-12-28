use std::{fs, path::Path, process::Command};

use serde_json::Value;

use crate::OrcaRunner;

const CUBE: &[u8] =
    include_bytes!("../../../../../tests/parity/mesh-edge-pairing/cube-control.3mf");
const TRUNCATED: &[u8] = include_bytes!("../../../../../tests/parity/model-load/truncated.3mf");
const INCOMPLETE_MODEL: &[u8] =
    include_bytes!("../../../../../tests/parity/model-load/incomplete-model.3mf");
type Action = (&'static [&'static str], &'static str);

const UNSLICED_EXPORT: Action = (&["--arrange", "0", "--export-3mf", "out.3mf"], "out.3mf");
const SLICED_EXPORT: Action = (
    &["--slice", "1", "--arrange", "0", "--export-3mf", "out.3mf"],
    "out.3mf",
);
const DIRECT_SLICE: Action = (
    &["--slice", "1", "--arrange", "0", "--outputdir", "out"],
    "out/plate_1.gcode",
);
const SETTINGS_EXPORT: Action = (&["--export-settings", "out.json"], "out.json");

#[derive(Clone, Copy)]
enum Outcome {
    ImportFailure,
    Success,
    BlockedWriter,
}

#[test]
fn unsliced_3mf_export_reports_model_load_failure() {
    compare(TRUNCATED, UNSLICED_EXPORT, Outcome::ImportFailure);
}

#[test]
fn sliced_3mf_export_reports_model_load_failure() {
    compare(INCOMPLETE_MODEL, SLICED_EXPORT, Outcome::ImportFailure);
}

#[test]
fn direct_3mf_slice_reports_model_load_failure() {
    compare(TRUNCATED, DIRECT_SLICE, Outcome::ImportFailure);
}

#[test]
fn settings_export_reports_3mf_model_load_failure() {
    compare(INCOMPLETE_MODEL, SETTINGS_EXPORT, Outcome::ImportFailure);
}

#[test]
fn valid_saved_cube_produces_the_requested_output() {
    for action in [
        UNSLICED_EXPORT,
        SLICED_EXPORT,
        DIRECT_SLICE,
        SETTINGS_EXPORT,
    ] {
        compare(CUBE, action, Outcome::Success);
    }
}

#[test]
fn valid_saved_cube_reports_a_blocked_3mf_writer_as_an_export_failure() {
    compare(CUBE, UNSLICED_EXPORT, Outcome::BlockedWriter);
}

fn compare(input: &[u8], action: Action, expected: Outcome) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    for (engine, bin) in [
        ("native", runner.bin().as_path()),
        ("ares", Path::new(env!("CARGO_BIN_EXE_ares"))),
    ] {
        let dir = runner.work_dir().join(engine);
        let output = dir.join(action.1);
        fs::create_dir_all(output.parent().unwrap()).unwrap();
        fs::write(dir.join("model.3mf"), input).unwrap();
        if matches!(expected, Outcome::BlockedWriter) {
            fs::create_dir(&output).unwrap();
            fs::write(output.join("sentinel"), b"keep\n").unwrap();
        }
        let args = [action.0, &["model.3mf"]].concat();
        fs::write(dir.join("argv.txt"), args.join("\n")).unwrap();
        let run = crate::runner::native_command::output(
            Command::new(bin)
                .current_dir(&dir)
                .env_remove("DISPLAY")
                .env_remove("WAYLAND_DISPLAY")
                .args(args),
        );
        let status = run.status.code();
        fs::write(dir.join("exit"), format!("{}\n", status.unwrap())).unwrap();
        fs::write(dir.join("stdout.log"), run.stdout).unwrap();
        fs::write(dir.join("stderr.log"), run.stderr).unwrap();

        let (exit, code) = match expected {
            Outcome::ImportFailure => {
                for name in ["out.3mf", "out.json", "plate_1.gcode", "out/plate_1.gcode"] {
                    assert!(!dir.join(name).exists(), "{dir:?}: wrote {name}");
                }
                (250, -6)
            }
            Outcome::Success => {
                assert!(
                    output.is_file() && fs::metadata(&output).unwrap().len() > 0,
                    "{output:?}"
                );
                (0, 0)
            }
            Outcome::BlockedWriter => {
                assert_eq!(fs::read(output.join("sentinel")).unwrap(), b"keep\n");
                assert!(!dir.join("plate_1.gcode").exists());
                (243, -13)
            }
        };
        let report = output.with_file_name("result.json");
        let bytes = fs::read(&report)
            .unwrap_or_else(|error| panic!("{report:?}: {error}; exit {status:?}"));
        let json: Value = serde_json::from_slice(&bytes).unwrap();
        assert_eq!(json["return_code"], code, "{report:?}; exit {status:?}");
        assert_eq!(status, Some(exit), "{dir:?}");
    }
}
