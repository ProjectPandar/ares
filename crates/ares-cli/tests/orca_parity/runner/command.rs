//! Portable file-backed command capture: never wait for inherited-handle EOF.
use super::{
    native_cleanup_abort,
    stages::{Captured, FailureKind, Stage, StageError, finish},
};
#[path = "command_attempt.rs"]
mod command_attempt;
#[path = "command_route.rs"]
mod command_route;
use command_attempt::{AttemptContext, AttemptValue};
use std::{
    ffi::OsString,
    path::{Path, PathBuf},
    time::{Duration, Instant},
};

/// Where and how long one command runs.
pub(super) struct Limits<'a> {
    pub(super) stage: Stage,
    pub(super) work: &'a Path,
    pub(super) timeout: Duration,
}

pub(super) fn run(
    bin: &Path,
    args: impl IntoIterator<Item = String>,
    envs: &[(&str, &str)],
    limits: Limits<'_>,
) -> Result<(), StageError> {
    let args = super::application::native_arguments(args.into_iter().collect())
        .map_err(|error| StageError::new(limits.stage, FailureKind::Io, error))?;
    run_exact(bin, args, envs, limits)
}

pub(super) fn run_cached(
    bin: &Path,
    args: impl IntoIterator<Item = String>,
    envs: &[(&str, &str)],
    limits: Limits<'_>,
) -> Result<(), StageError> {
    let args = super::application::native_arguments(args.into_iter().collect())
        .map_err(|error| StageError::new(limits.stage, FailureKind::Io, error))?;
    super::command_cache::run(bin, args, envs, limits)
}

pub(super) fn run_exact(
    bin: &Path,
    args: impl IntoIterator<Item = String>,
    envs: &[(&str, &str)],
    limits: Limits<'_>,
) -> Result<(), StageError> {
    run_recorded(bin, args, envs, limits).map(|_| ())
}

pub(super) fn run_recorded(
    bin: &Path,
    args: impl IntoIterator<Item = String>,
    envs: &[(&str, &str)],
    Limits {
        stage,
        work,
        timeout,
    }: Limits,
) -> Result<PathBuf, StageError> {
    let started = Instant::now();
    let mut timings = serde_json::json!({"clock": "monotonic", "unit": "microseconds"});
    let io_error = |error| StageError::new(stage, FailureKind::Io, error);
    let requested_bin = bin;
    let bin = std::path::absolute(bin).map_err(io_error)?;
    let directory = tempfile::Builder::new()
        .prefix("command-")
        .tempdir_in(work)
        .map_err(io_error)?
        .keep();
    let args: Vec<String> = args.into_iter().collect();
    let run_args: Vec<OsString> = args.iter().cloned().map(OsString::from).collect();
    let environment = [
        "ORCA_APPDIR",
        "ORCA_LIB_CACHE",
        "HOME",
        "XDG_CONFIG_HOME",
        "XDG_CACHE_HOME",
        "LC_ALL",
    ]
    .into_iter()
    .map(|key| {
        (
            key,
            std::env::var_os(key).map(|value| value.to_string_lossy().into_owned()),
        )
    })
    .collect::<std::collections::BTreeMap<_, _>>();
    std::fs::write(
        directory.join("command.json"),
        serde_json::to_vec_pretty(&serde_json::json!({
            "binary": bin, "requested_binary": requested_bin, "args": args, "stage": format!("{stage:?}"),
            "test_id": std::env::args().skip(1).find(|arg| arg.contains("::")),
            "cwd": work, "timeout_millis": timeout.as_millis(), "shutdown_grace_millis": 2000,
            "environment": environment, "set_environment": envs,
            "capture_policy": "file-backed; immutable length-bounded snapshots; no inherited-pipe EOF wait",
            "process_tree_termination": "not guaranteed",
        }))
        .unwrap(),
    )
    .map_err(io_error)?;
    timings["prepared_at_us"] = serde_json::json!(started.elapsed().as_micros());
    let test = native_cleanup_abort::test_name();
    let lane = native_cleanup_abort::lane();
    let config = native_cleanup_abort::RunConfig {
        artifact_dir: &directory,
        source_cwd: work,
        args: &run_args,
        test: &test,
        lane: &lane,
    };
    let executed = if command_route::native_oracle(&bin) {
        let mut context = AttemptContext {
            bin: &bin,
            envs,
            timeout,
            started,
            timings: &mut timings,
        };
        native_cleanup_abort::run_capped(&config, |plan, _| {
            command_attempt::execute(plan, &mut context)
        })
    } else {
        let plan = native_cleanup_abort::AttemptPlan::direct(work, &directory, run_args.clone())
            .map_err(|detail| StageError::new(stage, FailureKind::Io, detail))?;
        let mut context = AttemptContext {
            bin: &bin,
            envs,
            timeout,
            started,
            timings: &mut timings,
        };
        let run = command_attempt::execute(&plan, &mut context);
        Ok(native_cleanup_abort::RunSuccess {
            value: run.value,
            attempt: 1,
            attempt_root: plan.root.clone(),
            signal: run.signal,
            exit_code: run.exit_code,
            stdout: run.stdout,
            stderr: run.stderr,
        })
    };
    let finished = match executed {
        Ok(success) => {
            copy_attempt_side_evidence(&success.attempt_root, &directory)
                .map_err(|detail| StageError::new(stage, FailureKind::Io, detail))?;
            let AttemptValue {
                failure,
                status,
                spawn_error,
            } = success.value;
            if let Some(detail) = spawn_error {
                timed_finish(
                    &directory,
                    stage,
                    Some((FailureKind::Spawn, detail)),
                    Captured {
                        code: None,
                        status: "not spawned".into(),
                        stdout: Vec::new(),
                        stderr: Vec::new(),
                    },
                    (timings, started),
                )
            } else {
                let captured = Captured {
                    code: success.exit_code,
                    status,
                    stdout: success.stdout,
                    stderr: success.stderr,
                };
                timed_finish(&directory, stage, failure, captured, (timings, started))
            }
        }
        Err(native_cleanup_abort::RunError::Exhausted { last, marker }) => {
            let root = directory.join("attempts").join(format!(
                "attempt-{}",
                native_cleanup_abort::MAX_NATIVE_ATTEMPTS
            ));
            copy_attempt_side_evidence(&root, &directory)
                .map_err(|detail| StageError::new(stage, FailureKind::Io, detail))?;
            let detail = format!(
                "native cleanup abort reruns exhausted; marker={}; signal={:?}; exit_code={:?}",
                marker.display(),
                last.signal,
                last.exit_code
            );
            let status = last.signal.map_or_else(
                || "exhausted".to_owned(),
                |signal| format!("signal={signal}"),
            );
            let captured = Captured {
                code: last.exit_code,
                status,
                stdout: last.stdout,
                stderr: last.stderr,
            };
            timed_finish(
                &directory,
                stage,
                Some((FailureKind::OracleIncident, detail)),
                captured,
                (timings, started),
            )
        }
        Err(native_cleanup_abort::RunError::Setup { attempt, detail }) => {
            let detail =
                format!("native cleanup abort rerun setup failed at attempt {attempt}: {detail}");
            timed_finish(
                &directory,
                stage,
                Some((FailureKind::Io, detail)),
                Captured {
                    code: None,
                    status: "not spawned".into(),
                    stdout: Vec::new(),
                    stderr: Vec::new(),
                },
                (timings, started),
            )
        }
    };
    finished.map(|_| directory)
}

fn copy_attempt_side_evidence(attempt_root: &Path, directory: &Path) -> Result<(), String> {
    if same_path(attempt_root, directory) {
        return Ok(());
    }
    for name in ["stdout.live", "stderr.live"] {
        let source = attempt_root.join(name);
        if !source.is_file() {
            continue;
        }
        let destination = directory.join(name);
        if std::fs::symlink_metadata(&destination).is_ok() {
            std::fs::remove_file(&destination)
                .map_err(|error| format!("remove old {destination:?}: {error}"))?;
        }
        std::fs::hard_link(&source, &destination)
            .or_else(|_| std::fs::copy(&source, &destination).map(|_| ()))
            .map_err(|error| format!("copy {source:?} to {destination:?}: {error}"))?;
    }
    let lifecycle = attempt_root.join("lifecycle.json");
    if lifecycle.is_file() {
        std::fs::copy(&lifecycle, directory.join("lifecycle.json"))
            .map_err(|error| format!("copy {lifecycle:?}: {error}"))?;
    }
    Ok(())
}

fn same_path(left: &Path, right: &Path) -> bool {
    left == right
        || matches!(
            (std::fs::canonicalize(left), std::fs::canonicalize(right)),
            (Ok(left), Ok(right)) if left == right
        )
}

fn timed_finish(
    directory: &Path,
    stage: Stage,
    failure: Option<(FailureKind, String)>,
    captured: Captured,
    (mut timings, started): (serde_json::Value, Instant),
) -> Result<(), StageError> {
    let persist_started = Instant::now();
    let mut result = finish(directory, stage, failure, captured);
    timings["finish_persist_us"] = serde_json::json!(persist_started.elapsed().as_micros());
    timings["finish_completed_at_us"] = serde_json::json!(started.elapsed().as_micros());
    // The final timing-file write cannot measure its own duration. All other
    // synchronous persistence, including immutable captures/status, is covered.
    if let Err(error) = std::fs::write(
        directory.join("timings.json"),
        serde_json::to_vec_pretty(&timings).unwrap(),
    ) {
        let detail = format!("timing evidence I/O error: {error}");
        match &mut result {
            Err(primary) => primary.detail.push_str(&format!("; {detail}")),
            Ok(()) => {
                let mut error = StageError::new(stage, FailureKind::Io, detail);
                error.evidence = Some(directory.to_owned());
                result = Err(error);
            }
        }
    }
    result
}
