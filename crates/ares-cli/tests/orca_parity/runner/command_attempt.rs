use super::super::{
    native_cleanup_abort::{self, AttemptPlan, AttemptResult},
    stages::{FailureKind, capture_error},
};
use std::{
    fs::{self, File},
    io::Read,
    path::Path,
    process::{Child, Command, ExitStatus, Stdio},
    time::{Duration, Instant},
};

pub(super) struct AttemptValue {
    pub(super) failure: Option<(FailureKind, String)>,
    pub(super) status: String,
    pub(super) spawn_error: Option<String>,
}

pub(super) struct AttemptContext<'a> {
    pub(super) bin: &'a Path,
    pub(super) envs: &'a [(&'a str, &'a str)],
    pub(super) timeout: Duration,
    pub(super) started: Instant,
    pub(super) timings: &'a mut serde_json::Value,
}

pub(super) fn execute(
    plan: &AttemptPlan,
    context: &mut AttemptContext<'_>,
) -> AttemptResult<AttemptValue> {
    let stdout_path = plan.root.join("stdout.live");
    let stderr_path = plan.root.join("stderr.live");
    let stdout_file = File::create(&stdout_path).expect("create attempt stdout.live");
    let stderr_file = File::create(&stderr_path).expect("create attempt stderr.live");
    let spawn_started = Instant::now();
    let spawned = Command::new(context.bin)
        .args(&plan.args)
        .envs(context.envs.iter().copied())
        .env("TMPDIR", &plan.tmp)
        .current_dir(&plan.cwd)
        .stdin(Stdio::null())
        .stdout(Stdio::from(stdout_file))
        .stderr(Stdio::from(stderr_file))
        .spawn();
    context.timings["spawn_us"] = serde_json::json!(spawn_started.elapsed().as_micros());
    context.timings["spawn_returned_at_us"] =
        serde_json::json!(context.started.elapsed().as_micros());
    let mut child = match spawned {
        Ok(child) => child,
        Err(error) => {
            return AttemptResult {
                value: AttemptValue {
                    failure: None,
                    status: "not spawned".into(),
                    spawn_error: Some(error.to_string()),
                },
                pid: 0,
                signal: None,
                exit_code: None,
                stdout: Vec::new(),
                stderr: Vec::new(),
            };
        }
    };
    let pid = child.id();
    let deadline = Instant::now() + context.timeout;
    let mut failure = None;
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break Some(status),
            Ok(None) if Instant::now() < deadline => std::thread::sleep(Duration::from_millis(10)),
            result => {
                let reason = match result {
                    Err(error) => (FailureKind::Wait, error.to_string()),
                    Ok(_) => (FailureKind::Timeout, "orca-slicer timed out".into()),
                };
                context.timings["failure_detected_at_us"] =
                    serde_json::json!(context.started.elapsed().as_micros());
                let (reaped, shutdown, shutdown_timings) = shutdown(&mut child);
                context.timings["shutdown"] = shutdown_timings;
                failure = Some((reason.0, format!("{}; {shutdown}", reason.1)));
                break reaped;
            }
        }
    };
    context.timings["child_wait_completed_at_us"] =
        serde_json::json!(context.started.elapsed().as_micros());
    if failure.is_none() && status.is_some_and(|status| !status.success()) {
        failure = Some((FailureKind::Process, "unsuccessful Orca process".into()));
    }
    let lifecycle_started = Instant::now();
    let lifecycle = serde_json::json!({
        "direct_child_pid": pid,
        "direct_child_reaped": status.is_some(),
        "native_status": status.map(|status| status.to_string()),
        "process_tree_termination": "not guaranteed",
    });
    if let Err(error) = fs::write(
        plan.root.join("lifecycle.json"),
        serde_json::to_vec_pretty(&lifecycle).unwrap(),
    ) {
        capture_error(&mut failure, error.to_string());
    }
    context.timings["lifecycle_persist_us"] =
        serde_json::json!(lifecycle_started.elapsed().as_micros());
    let snapshot_started = Instant::now();
    let (stdout, stdout_error) = snapshot(&stdout_path);
    context.timings["stdout_snapshot_us"] =
        serde_json::json!(snapshot_started.elapsed().as_micros());
    let snapshot_started = Instant::now();
    let (stderr, stderr_error) = snapshot(&stderr_path);
    context.timings["stderr_snapshot_us"] =
        serde_json::json!(snapshot_started.elapsed().as_micros());
    for error in [stdout_error, stderr_error].into_iter().flatten() {
        capture_error(&mut failure, error);
    }
    context.timings["snapshots_completed_at_us"] =
        serde_json::json!(context.started.elapsed().as_micros());
    AttemptResult {
        value: AttemptValue {
            failure,
            status: status.map_or_else(|| "unavailable".into(), |status| status.to_string()),
            spawn_error: None,
        },
        pid,
        signal: status
            .as_ref()
            .and_then(native_cleanup_abort::terminating_signal),
        exit_code: status.as_ref().and_then(|status| status.code()),
        stdout,
        stderr,
    }
}

fn shutdown(child: &mut Child) -> (Option<ExitStatus>, String, serde_json::Value) {
    let kill_started = Instant::now();
    let kill = child.kill();
    let kill_us = kill_started.elapsed().as_micros();
    let reap_started = Instant::now();
    let deadline = Instant::now() + Duration::from_secs(2);
    let reap = loop {
        match child.try_wait() {
            Ok(None) if Instant::now() < deadline => std::thread::sleep(Duration::from_millis(10)),
            result => break result,
        }
    };
    let detail = format!("kill={kill:?}; reap={reap:?}");
    // None/error is an explicitly unreaped child, never a successful stage.
    (
        reap.ok().flatten(),
        detail,
        serde_json::json!({"kill_us": kill_us, "reap_us": reap_started.elapsed().as_micros()}),
    )
}

fn snapshot(path: &Path) -> (Vec<u8>, Option<String>) {
    let mut bytes = Vec::new();
    let result = (|| -> std::io::Result<()> {
        let file = File::open(path)?;
        let length = file.metadata()?.len();
        file.take(length).read_to_end(&mut bytes)?;
        Ok(())
    })();
    (
        bytes,
        result
            .err()
            .map(|error| format!("snapshot {path:?}: {error}")),
    )
}
