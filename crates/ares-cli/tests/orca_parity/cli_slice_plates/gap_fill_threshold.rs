use std::{
    ffi::OsString,
    fs,
    path::Path,
    process::{Command, ExitStatus, Output, Stdio},
};

use super::super::cli_no_check::inventory;
use crate::{
    artifacts,
    golden::compare_ordered_bytes_generator_only,
    native_wall_clock::result_comparison_bytes,
    runner::{OrcaRunner, native_cleanup_abort, repo_root},
};

const MK4: &str = "tests/parity/adaptive-cubic-bodies/mk4-stock.3mf";

#[test]
fn negative_filter_out_gap_fill_slices_identical_gcode_like_native() {
    verify_slice_parity(MK4, &["--filter-out-gap-fill", "-1"]);
}

fn verify_slice_parity(model: &str, options: &[&str]) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = work_root();
    let input = input_path(model);
    let argv = argv(&input, options);
    fs::write(root.join("argv.json"), serde_json::to_vec(&argv).unwrap()).unwrap();
    let native = run_engine(runner.bin(), &root, "native", &argv, true);
    let ares = run_engine(
        Path::new(env!("CARGO_BIN_EXE_ares")),
        &root,
        "ares",
        &argv,
        true,
    );
    assert!(native.status.success(), "{root:?}");
    assert_eq!(ares.status.code(), native.status.code(), "{root:?}");
    assert_eq!(ares.stdout, native.stdout, "{root:?}");
    assert_eq!(ares.stderr, native.stderr, "{root:?}");
    assert_eq!(
        inventory(&root.join("ares/cwd")),
        inventory(&root.join("native/cwd")),
        "{root:?}"
    );
    compare_output_dir(
        &root.join("native/cwd/out"),
        &root.join("ares/cwd/out"),
        &root,
    );
}

fn compare_output_dir(native: &Path, ares: &Path, root: &Path) {
    let mut names = fs::read_dir(native)
        .unwrap()
        .map(|entry| entry.unwrap().file_name())
        .collect::<Vec<_>>();
    names.sort();
    let mut actual = fs::read_dir(ares)
        .unwrap()
        .map(|entry| entry.unwrap().file_name())
        .collect::<Vec<_>>();
    actual.sort();
    assert_eq!(actual, names, "{root:?}");
    let mut gcodes = 0;
    for name in names {
        let native_path = native.join(&name);
        let ares_path = ares.join(&name);
        if name == "result.json" {
            let native_bytes = fs::read(&native_path).unwrap();
            let ares_bytes = fs::read(&ares_path).unwrap();
            assert_eq!(
                result_comparison_bytes(&ares_bytes),
                result_comparison_bytes(&native_bytes),
                "result.json: {root:?}"
            );
        } else if name.to_string_lossy().ends_with(".gcode") {
            let native_bytes = fs::read(&native_path).unwrap();
            let ares_bytes = fs::read(&ares_path).unwrap();
            compare_ordered_bytes_generator_only(&native_bytes, &ares_bytes)
                .unwrap_or_else(|error| panic!("{root:?}: {error}"));
            gcodes += 1;
        }
    }
    assert!(gcodes > 0, "{root:?}");
}

fn work_root() -> std::path::PathBuf {
    tempfile::Builder::new()
        .prefix("gap-fill-threshold-")
        .tempdir_in(artifacts::root_from_env().unwrap())
        .unwrap()
        .keep()
}

fn input_path(model: &str) -> std::path::PathBuf {
    fs::canonicalize(repo_root().join(model)).unwrap()
}

fn argv(input: &Path, options: &[&str]) -> Vec<OsString> {
    let mut argv: Vec<OsString> = ["--slice", "1", "--outputdir", "out"]
        .into_iter()
        .chain(options.iter().copied())
        .map(OsString::from)
        .collect();
    argv.push(input.to_owned().into_os_string());
    argv
}

fn run_engine(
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
