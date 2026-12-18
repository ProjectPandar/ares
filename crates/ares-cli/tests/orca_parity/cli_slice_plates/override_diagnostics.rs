use std::{
    ffi::OsString,
    fs,
    path::Path,
    process::{Command, ExitStatus, Output, Stdio},
};

use super::super::cli_no_check::inventory;
use crate::{
    artifacts,
    native_wall_clock::result_comparison_bytes,
    runner::{OrcaRunner, native_cleanup_abort, repo_root},
};

const MK4: &str = "tests/parity/adaptive-cubic-bodies/mk4-stock.3mf";
const X1C: &str = "tests/parity/adaptive-cubic-bodies/x1c-stock.3mf";
const PREREQUISITE: &str =
    "filament_is_mixed: must be set when mixed filament parameters are specified";
const SHORT_COMPONENTS: &str =
    "filament_mixed_components: slot 1: at least 2 components required (got 1)";
const TECHNOLOGY_STDOUT: &[u8] = b"run found error, return -7, exit...\n";

#[test]
fn mixed_sublayer_ratios_override_requires_is_mixed_at_cli_setup() {
    verify_cli_validation(
        X1C,
        &["--filament-mixed-sublayer-ratios", "1"],
        PREREQUISITE,
    );
}

#[test]
fn mixed_is_mixed_override_reports_empty_components_at_cli_setup() {
    verify_cli_validation(
        X1C,
        &["--filament-is-mixed=1"],
        "filament_mixed_components: slot 1: empty component list",
    );
}

#[test]
fn mixed_components_override_requires_is_mixed_at_cli_setup() {
    verify_cli_validation(X1C, &["--filament-mixed-components", "1"], PREREQUISITE);
}

#[test]
fn mixed_gradient_override_requires_is_mixed_at_cli_setup() {
    verify_cli_validation(MK4, &["--filament-mixed-gradient=1"], PREREQUISITE);
}

#[test]
fn mixed_is_mixed_with_components_override_reports_short_list_at_cli_setup() {
    verify_cli_validation(
        X1C,
        &["--filament-is-mixed=1", "--filament-mixed-components=1"],
        SHORT_COMPONENTS,
    );
}

#[test]
fn mixed_complete_override_reports_short_list_at_cli_setup() {
    verify_cli_validation(
        X1C,
        &[
            "--filament-is-mixed=1",
            "--filament-mixed-components=1",
            "--filament-mixed-sublayer-ratios=1",
            "--filament-mixed-gradient=1",
            "--filament-mixed-gradient-range=0.1,0.9",
            "--filament-mixed-gradient-curve=0,0|1,1",
        ],
        SHORT_COMPONENTS,
    );
}

#[test]
fn mixed_components_vector_override_requires_is_mixed_at_cli_setup() {
    verify_cli_validation(X1C, &["--filament-mixed-components", "1;2"], PREREQUISITE);
}

#[test]
fn printer_technology_sla_override_reports_source_byte_on_x1c() {
    verify_technology_mismatch(X1C);
}

#[test]
fn printer_technology_sla_override_reports_source_byte_on_mk4() {
    verify_technology_mismatch(MK4);
}

#[test]
fn printer_technology_sla_override_preexisting_outputdir_matches_report_on_x1c() {
    verify_technology_report(X1C);
}

#[test]
fn printer_technology_sla_override_preexisting_outputdir_matches_report_on_mk4() {
    verify_technology_report(MK4);
}

fn verify_cli_validation(model: &str, options: &[&str], detail: &str) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = work_root();
    let input = input_path(model);
    let argv = argv(&input, options);
    fs::write(root.join("argv.json"), serde_json::to_vec(&argv).unwrap()).unwrap();
    let native = run_engine(runner.bin(), &root, "native", &argv, false);
    let ares = run_engine(
        Path::new(env!("CARGO_BIN_EXE_ares")),
        &root,
        "ares",
        &argv,
        false,
    );
    let expected = format!("Params in command line error: \n{detail}\nsetup params error\n");
    assert_eq!(native.status.code(), Some(254), "{root:?}");
    assert_eq!(native.stdout, b"", "{root:?}");
    assert_eq!(native.stderr, expected.as_bytes(), "{root:?}");
    assert_eq!(
        inventory(&root.join("native/cwd")),
        Vec::<String>::new(),
        "{root:?}"
    );
    assert_eq!(ares.status.code(), Some(254), "{root:?}");
    assert_eq!(ares.stdout, native.stdout, "{root:?}");
    assert_eq!(ares.stderr, native.stderr, "{root:?}");
    assert_eq!(
        inventory(&root.join("ares/cwd")),
        Vec::<String>::new(),
        "{root:?}"
    );
}

fn verify_technology_mismatch(model: &str) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = work_root();
    let input = input_path(model);
    let argv = argv(&input, &["--printer-technology", "SLA"]);
    fs::write(root.join("argv.json"), serde_json::to_vec(&argv).unwrap()).unwrap();
    let native = run_engine(runner.bin(), &root, "native", &argv, false);
    let ares = run_engine(
        Path::new(env!("CARGO_BIN_EXE_ares")),
        &root,
        "ares",
        &argv,
        false,
    );
    let mut expected = b"invalid printer_technology ".to_vec();
    expected.push(1);
    expected.extend_from_slice(format!(", from source file {}\n", input.display()).as_bytes());
    assert_eq!(native.status.code(), Some(249), "{root:?}");
    assert_eq!(native.stdout, TECHNOLOGY_STDOUT, "{root:?}");
    assert_eq!(native.stderr, expected, "{root:?}");
    assert_eq!(native.stderr[27], 1, "{root:?}");
    assert_eq!(
        inventory(&root.join("native/cwd")),
        Vec::<String>::new(),
        "{root:?}"
    );
    assert_eq!(ares.status.code(), Some(249), "{root:?}");
    assert_eq!(ares.stdout, native.stdout, "{root:?}");
    assert_eq!(ares.stderr, native.stderr, "{root:?}");
    assert_eq!(
        inventory(&root.join("ares/cwd")),
        Vec::<String>::new(),
        "{root:?}"
    );
}

fn verify_technology_report(model: &str) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = work_root();
    let input = input_path(model);
    let argv = argv(&input, &["--printer-technology", "SLA"]);
    fs::write(root.join("argv.json"), serde_json::to_vec(&argv).unwrap()).unwrap();
    let native = run_engine(runner.bin(), &root, "native", &argv, true);
    let ares = run_engine(
        Path::new(env!("CARGO_BIN_EXE_ares")),
        &root,
        "ares",
        &argv,
        true,
    );
    assert_eq!(native.status.code(), Some(249), "{root:?}");
    assert_eq!(native.stdout, TECHNOLOGY_STDOUT, "{root:?}");
    assert_eq!(ares.status.code(), native.status.code(), "{root:?}");
    assert_eq!(ares.stdout, native.stdout, "{root:?}");
    let native_report = fs::read(root.join("native/cwd/out/result.json")).unwrap();
    let ares_report = fs::read(root.join("ares/cwd/out/result.json")).unwrap();
    assert_eq!(
        result_comparison_bytes(&ares_report),
        result_comparison_bytes(&native_report),
        "{root:?}"
    );
}

pub(super) fn work_root() -> std::path::PathBuf {
    tempfile::Builder::new()
        .prefix("override-diagnostics-")
        .tempdir_in(artifacts::root_from_env().unwrap())
        .unwrap()
        .keep()
}

pub(super) fn input_path(model: &str) -> std::path::PathBuf {
    fs::canonicalize(repo_root().join(model)).unwrap()
}

pub(super) fn argv(input: &Path, options: &[&str]) -> Vec<OsString> {
    let mut argv: Vec<OsString> = ["--slice", "1", "--outputdir", "out"]
        .into_iter()
        .chain(options.iter().copied())
        .map(OsString::from)
        .collect();
    argv.push(input.to_owned().into_os_string());
    argv
}

pub(super) fn run_engine(
    bin: &Path,
    root: &Path,
    engine: &str,
    argv: &[OsString],
    create_output: bool,
) -> Output {
    let run = root.join(engine);
    let cwd = root.join("cwd");
    fs::create_dir_all(&cwd).unwrap();
    if create_output {
        fs::create_dir_all(cwd.join("out")).unwrap();
    }
    fs::create_dir_all(&run).unwrap();
    let appdir = crate::orca_job_appdir::job_appdir(run.join("app"));
    let output = if engine == "native" {
        let test = native_cleanup_abort::test_name();
        let lane = native_cleanup_abort::lane();
        let config = native_cleanup_abort::RunConfig {
            artifact_dir: &run,
            source_cwd: &cwd,
            args: argv,
            test: &test,
            lane: &lane,
        };
        let executed = native_cleanup_abort::run_capped(&config, |plan, _| {
            let child = Command::new(bin)
                .current_dir(&plan.cwd)
                .env("TMPDIR", &plan.tmp)
                .env("ORCA_250_JOB_APPDIR", &appdir)
                .env("ORCA_JOB_APPDIR", &appdir)
                .args(&plan.args)
                .stdin(Stdio::null())
                .stdout(Stdio::piped())
                .stderr(Stdio::piped())
                .spawn()
                .unwrap();
            let pid = child.id();
            let output = child.wait_with_output().unwrap();
            native_cleanup_abort::AttemptResult {
                value: (),
                pid,
                signal: native_cleanup_abort::terminating_signal(&output.status),
                exit_code: output.status.code(),
                stdout: output.stdout,
                stderr: output.stderr,
            }
        });
        match executed {
            Ok(success) => {
                fs::rename(&cwd, run.join("cwd")).unwrap();
                Output {
                    status: attempt_status(success.signal, success.exit_code),
                    stdout: success.stdout,
                    stderr: success.stderr,
                }
            }
            Err(native_cleanup_abort::RunError::Exhausted { last, marker }) => {
                native_cleanup_abort::exhausted_panic(&test, &lane, &last, &marker);
            }
            Err(native_cleanup_abort::RunError::Setup { attempt, detail }) => {
                panic!("native cleanup abort rerun setup failed at attempt {attempt}: {detail}")
            }
        }
    } else {
        let tmp = run.join("tmp");
        fs::create_dir_all(&tmp).unwrap();
        let child = Command::new(bin)
            .current_dir(&cwd)
            .env("TMPDIR", &tmp)
            .env("ORCA_250_JOB_APPDIR", &appdir)
            .env("ORCA_JOB_APPDIR", &appdir)
            .args(argv)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        let output = child.wait_with_output().unwrap();
        fs::rename(&cwd, run.join("cwd")).unwrap();
        output
    };
    fs::write(run.join("exit"), format!("{:?}\n", output.status.code())).unwrap();
    fs::write(run.join("stderr"), &output.stderr).unwrap();
    fs::write(run.join("stdout"), &output.stdout).unwrap();
    output
}

fn attempt_status(signal: Option<i32>, exit_code: Option<i32>) -> ExitStatus {
    use std::os::unix::process::ExitStatusExt;
    match (exit_code, signal) {
        (Some(code), _) => ExitStatus::from_raw((code & 0xff) << 8),
        (None, Some(signal)) => ExitStatus::from_raw(signal),
        (None, None) => ExitStatus::from_raw(0),
    }
}
