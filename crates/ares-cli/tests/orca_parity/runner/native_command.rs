use std::{
    ffi::OsString,
    path::{Path, PathBuf},
    process::{Command, ExitStatus, Output, Stdio},
};

use super::native_cleanup_abort::{self, AttemptPlan, AttemptResult, RunConfig, RunError};

struct Invocation {
    bin: OsString,
    cwd: PathBuf,
    args: Vec<OsString>,
    envs: Vec<(OsString, Option<OsString>)>,
}

impl Invocation {
    fn from_command(command: &Command) -> Self {
        let bin = command.get_program().to_owned();
        let cwd = command
            .get_current_dir()
            .map(Path::to_path_buf)
            .unwrap_or_else(|| std::env::current_dir().unwrap());
        let args = command.get_args().map(OsString::from).collect();
        let envs = command
            .get_envs()
            .map(|(key, value)| (key.to_owned(), value.map(OsString::from)))
            .collect();
        Self {
            bin,
            cwd,
            args,
            envs,
        }
    }

    fn command(&self, plan: &AttemptPlan) -> Command {
        let mut command = Command::new(&self.bin);
        command.current_dir(&plan.cwd);
        for (key, value) in &self.envs {
            match value {
                Some(value) => {
                    command.env(key, value);
                }
                None => {
                    command.env_remove(key);
                }
            }
        }
        command
            .env("TMPDIR", &plan.tmp)
            .args(&plan.args)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        #[cfg(windows)]
        command.env("TMP", &plan.tmp).env("TEMP", &plan.tmp);
        command
    }
}

pub(crate) fn is_native(bin: &Path) -> bool {
    let declared = std::env::var_os("ARES_ORCA_BIN")
        .map(PathBuf::from)
        .or_else(|| {
            let script = crate::runner::repo_root().join("scripts/orca-parity.sh");
            script.exists().then_some(script)
        })
        .and_then(|path| std::fs::canonicalize(path).ok());
    let Some(declared) = declared else {
        return false;
    };
    std::fs::canonicalize(bin).ok().as_deref() == Some(declared.as_path())
}

pub(crate) fn run(command: &mut Command, artifact_dir: &Path) -> Output {
    let invocation = Invocation::from_command(command);
    run_invocation(invocation, artifact_dir, |_plan, command| {
        let child = command.spawn().unwrap();
        let pid = child.id();
        let output = child.wait_with_output().unwrap();
        AttemptResult {
            value: (),
            pid,
            signal: native_cleanup_abort::terminating_signal(&output.status),
            exit_code: output.status.code(),
            stdout: output.stdout,
            stderr: output.stderr,
        }
    })
}

pub(crate) fn run_with(
    command: &mut Command,
    artifact_dir: &Path,
    execute: impl FnMut(&AttemptPlan, &mut Command) -> AttemptResult<()>,
) -> Output {
    let invocation = Invocation::from_command(command);
    run_invocation(invocation, artifact_dir, execute)
}

/// Runs a test-built command, applying the capped rerun only when it invokes
/// the Native executable. Ares commands keep their plain `output()` path.
pub(crate) fn output(command: &mut Command) -> Output {
    let cwd = command
        .get_current_dir()
        .expect("Native-wrapped command must set an explicit current_dir");
    let artifact = cwd.with_extension("capture");
    if is_native(Path::new(command.get_program())) {
        run(command, &artifact)
    } else {
        command.output().unwrap()
    }
}

fn run_invocation(
    invocation: Invocation,
    artifact_dir: &Path,
    mut execute: impl FnMut(&AttemptPlan, &mut Command) -> AttemptResult<()>,
) -> Output {
    let test = native_cleanup_abort::test_name();
    let lane = native_cleanup_abort::lane();
    let config = RunConfig {
        artifact_dir,
        source_cwd: &invocation.cwd,
        args: &invocation.args,
        test: &test,
        lane: &lane,
    };
    let executed = native_cleanup_abort::run_capped(&config, |plan, _| {
        let mut command = invocation.command(plan);
        execute(plan, &mut command)
    });
    match executed {
        Ok(success) => Output {
            status: exit_status(success.signal, success.exit_code),
            stdout: success.stdout,
            stderr: success.stderr,
        },
        Err(RunError::Exhausted { last, marker }) => {
            exhausted(&test, &lane, &last, &marker);
        }
        Err(RunError::Setup { attempt, detail }) => {
            panic!("native cleanup abort rerun setup failed at attempt {attempt}: {detail}")
        }
    }
}

#[cfg(unix)]
fn exit_status(signal: Option<i32>, exit_code: Option<i32>) -> ExitStatus {
    use std::os::unix::process::ExitStatusExt;
    match (exit_code, signal) {
        (Some(code), _) => ExitStatus::from_raw((code & 0xff) << 8),
        (None, Some(signal)) => ExitStatus::from_raw(signal),
        (None, None) => unreachable!("terminated process has an exit code or a signal"),
    }
}

#[cfg(windows)]
fn exit_status(_signal: Option<i32>, exit_code: Option<i32>) -> ExitStatus {
    use std::os::windows::process::ExitStatusExt;
    ExitStatus::from_raw(exit_code.unwrap_or(1) as u32)
}

fn exhausted(test: &str, lane: &str, last: &AttemptResult<()>, marker: &Path) -> ! {
    #[cfg(target_os = "linux")]
    {
        native_cleanup_abort::exhausted_panic(test, lane, last, marker)
    }
    #[cfg(not(target_os = "linux"))]
    {
        let _ = (test, lane, last);
        panic!(
            "native cleanup abort reruns exhausted; marker={}",
            marker.display()
        )
    }
}
