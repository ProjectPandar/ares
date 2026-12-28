#![cfg(target_os = "linux")]

use std::{
    ffi::OsString,
    fs,
    path::{Path, PathBuf},
    process::Command,
};

use crate::{artifacts, native_wall_clock::result_comparison_bytes, runner::OrcaRunner};

const CUBE10: &[u8] =
    include_bytes!("../../../../tests/parity/cli-explicit-machine-limits/cube10.stl");
const BBL1: &[u8] =
    include_bytes!("../../../../tests/parity/bbl-jerk-tail-precision/stock-control.3mf");
const BBL2: &[u8] = include_bytes!("../../../../tests/parity/validation/print-bed-two-plates.3mf");

struct Outcome {
    code: Option<i32>,
    stdout: Vec<u8>,
    stderr: Vec<u8>,
    result: Option<Vec<u8>>,
}

fn run(bin: &Path, root: &Path, engine: &str, args: &[OsString]) -> Outcome {
    let work = root.join(engine);
    let cwd = work.join("cwd");
    let tmp = work.join("tmp");
    fs::create_dir_all(&cwd).unwrap();
    fs::create_dir_all(&tmp).unwrap();
    let appdir = crate::orca_job_appdir::job_appdir(work.join("app"));
    let output = crate::runner::native_command::output(
        Command::new(bin)
            .current_dir(&cwd)
            .env("TMPDIR", tmp)
            .env("ORCA_250_JOB_APPDIR", &appdir)
            .env("ORCA_JOB_APPDIR", &appdir)
            .args(args),
    );
    let result = fs::read(cwd.join("result.json"))
        .ok()
        .map(|bytes| result_comparison_bytes(&bytes).to_vec());
    let stderr = String::from_utf8(output.stderr)
        .unwrap()
        .replace(&cwd.to_string_lossy().into_owned(), "<CWD>")
        .replace(&root.to_string_lossy().into_owned(), "<ROOT>")
        .into_bytes();
    Outcome {
        code: output.status.code(),
        stdout: output.stdout,
        stderr,
        result,
    }
}

fn compare(
    runner: &OrcaRunner,
    name: &str,
    input: (&str, &[u8]),
    extra: &[String],
) -> (Outcome, Outcome) {
    let root = tempfile::Builder::new()
        .prefix(&format!("inspect-mesh-{name}-"))
        .tempdir_in(artifacts::root_from_env().unwrap())
        .unwrap();
    let input_path: PathBuf = root.path().join(input.0);
    fs::write(&input_path, input.1).unwrap();
    let mut args: Vec<OsString> = vec!["--inspect-mesh".into()];
    args.extend(extra.iter().map(OsString::from));
    args.push(input_path.into());
    let native = run(runner.bin(), root.path(), "native", &args);
    let ares = run(
        Path::new(env!("CARGO_BIN_EXE_ares")),
        root.path(),
        "ares",
        &args,
    );
    (native, ares)
}

fn assert_same(native: &Outcome, ares: &Outcome) {
    assert_eq!(ares.code, native.code);
    assert_eq!(ares.stdout, native.stdout);
    assert_eq!(ares.stderr, native.stderr);
    assert_eq!(ares.result, native.result);
}

#[test]
fn inspect_mesh_cube_plane_order_and_zero_signs_match_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let (native, ares) = compare(&runner, "cube", ("cube10.stl", CUBE10), &[]);
    assert_eq!(native.code, Some(0));
    assert_same(&native, &ares);
}

#[test]
fn inspect_mesh_saved_projects_with_presets_match_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let profiles = crate::runner::repo_root().join("OrcaSlicer/resources/profiles/BBL");
    let cases = [
        (
            "bbl1",
            ("project.3mf", BBL1),
            profiles.join("machine/Bambu Lab X1 Carbon 0.4 nozzle.json"),
            profiles.join("process/0.20mm Standard @BBL X1C.json"),
            profiles.join("filament/Bambu PLA Basic @BBL X1C.json"),
        ),
        (
            "bbl2",
            ("project.3mf", BBL2),
            profiles.join("machine/Bambu Lab X2D 0.4 nozzle.json"),
            profiles.join("process/0.20mm Standard @BBL X2D.json"),
            profiles.join("filament/Bambu PLA Basic @BBL X2D 0.4 nozzle.json"),
        ),
    ];
    for (name, input, machine, process, filament) in cases {
        let extra = vec![
            "--load-settings".to_owned(),
            format!("{};{}", machine.display(), process.display()),
            "--load-filaments".to_owned(),
            filament.display().to_string(),
        ];
        let (native, ares) = compare(&runner, name, input, &extra);
        assert_eq!(native.code, Some(0), "{name}");
        assert_same(&native, &ares);
    }
}
