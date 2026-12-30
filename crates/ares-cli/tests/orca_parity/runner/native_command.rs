use std::{
    ffi::{OsStr, OsString},
    io,
    path::{Path, PathBuf},
    process::{Command as StdCommand, ExitStatus, Output, Stdio},
};

use super::native_cleanup_abort::{self, AttemptPlan, AttemptResult, RunConfig, RunError};

struct Invocation {
    bin: OsString,
    cwd: PathBuf,
    args: Vec<OsString>,
    envs: Vec<(OsString, Option<OsString>)>,
}

impl Invocation {
    fn from_command(command: &StdCommand) -> Self {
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

    fn command(&self, plan: &AttemptPlan) -> StdCommand {
        let mut command = StdCommand::new(&self.bin);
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

/// `std::process::Command` calls the parity tests use, routing the official
/// oracle's `output` and `status` through the capped cleanup-abort rerun.
pub(crate) struct Command {
    inner: StdCommand,
}

impl std::fmt::Debug for Command {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.inner.fmt(formatter)
    }
}

impl Command {
    pub(crate) fn new(program: impl AsRef<OsStr>) -> Self {
        Self {
            inner: StdCommand::new(program),
        }
    }

    pub(crate) fn arg(&mut self, arg: impl AsRef<OsStr>) -> &mut Self {
        self.inner.arg(arg);
        self
    }

    pub(crate) fn args<I, S>(&mut self, args: I) -> &mut Self
    where
        I: IntoIterator<Item = S>,
        S: AsRef<OsStr>,
    {
        self.inner.args(args);
        self
    }

    pub(crate) fn current_dir(&mut self, dir: impl AsRef<Path>) -> &mut Self {
        self.inner.current_dir(dir);
        self
    }

    pub(crate) fn env(&mut self, key: impl AsRef<OsStr>, value: impl AsRef<OsStr>) -> &mut Self {
        self.inner.env(key, value);
        self
    }

    pub(crate) fn envs<I, K, V>(&mut self, envs: I) -> &mut Self
    where
        I: IntoIterator<Item = (K, V)>,
        K: AsRef<OsStr>,
        V: AsRef<OsStr>,
    {
        self.inner.envs(envs);
        self
    }

    pub(crate) fn env_remove(&mut self, key: impl AsRef<OsStr>) -> &mut Self {
        self.inner.env_remove(key);
        self
    }

    pub(crate) fn env_clear(&mut self) -> &mut Self {
        self.inner.env_clear();
        self
    }

    pub(crate) fn stdin(&mut self, config: impl Into<Stdio>) -> &mut Self {
        self.inner.stdin(config);
        self
    }

    pub(crate) fn stdout(&mut self, config: impl Into<Stdio>) -> &mut Self {
        self.inner.stdout(config);
        self
    }

    pub(crate) fn stderr(&mut self, config: impl Into<Stdio>) -> &mut Self {
        self.inner.stderr(config);
        self
    }

    pub(crate) fn as_std_mut(&mut self) -> &mut StdCommand {
        &mut self.inner
    }

    pub(crate) fn get_program(&self) -> &OsStr {
        self.inner.get_program()
    }

    pub(crate) fn get_args(&self) -> std::process::CommandArgs<'_> {
        self.inner.get_args()
    }

    fn artifact_dir(&self) -> PathBuf {
        let cwd = self
            .inner
            .get_current_dir()
            .map(Path::to_path_buf)
            .unwrap_or_else(|| std::env::current_dir().expect("current directory"));
        cwd.with_extension("oracle")
    }

    pub(crate) fn output(&mut self) -> io::Result<Output> {
        if is_native(Path::new(self.inner.get_program())) {
            let artifact = self.artifact_dir();
            Ok(run(&mut self.inner, &artifact))
        } else {
            self.inner.output()
        }
    }

    pub(crate) fn status(&mut self) -> io::Result<ExitStatus> {
        if is_native(Path::new(self.inner.get_program())) {
            let artifact = self.artifact_dir();
            Ok(run(&mut self.inner, &artifact).status)
        } else {
            self.inner.status()
        }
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

pub(crate) fn run(command: &mut StdCommand, artifact_dir: &Path) -> Output {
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
    command: &mut StdCommand,
    artifact_dir: &Path,
    execute: impl FnMut(&AttemptPlan, &mut StdCommand) -> AttemptResult<()>,
) -> Output {
    let invocation = Invocation::from_command(command);
    run_invocation(invocation, artifact_dir, execute)
}

fn run_invocation(
    invocation: Invocation,
    artifact_dir: &Path,
    mut execute: impl FnMut(&AttemptPlan, &mut StdCommand) -> AttemptResult<()>,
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
        let mut result = execute(plan, &mut command);
        for stream in [&mut result.stdout, &mut result.stderr] {
            *stream = replace_path(stream, &plan.cwd, &invocation.cwd);
        }
        result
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

/// An attempt runs in its own folder, but its messages name the folder of the command.
fn replace_path(text: &[u8], from: &Path, to: &Path) -> Vec<u8> {
    let from = from.as_os_str().as_encoded_bytes();
    let mut output = Vec::with_capacity(text.len());
    let mut rest = text;
    while let Some(at) = rest.windows(from.len()).position(|part| part == from) {
        output.extend_from_slice(&rest[..at]);
        output.extend_from_slice(to.as_os_str().as_encoded_bytes());
        rest = &rest[at + from.len()..];
    }
    output.extend_from_slice(rest);
    output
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
