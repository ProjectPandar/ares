use std::{
    ffi::OsString,
    fs,
    path::{Path, PathBuf},
    process::ExitStatus,
};

#[path = "native_cleanup_attempt.rs"]
mod attempt;
pub(crate) use attempt::AttemptPlan;
const ABORT_EXCEPTION_LINE: &[u8] =
    b"terminate called after throwing an instance of 'boost::filesystem::filesystem_error'";
const ABORT_MESSAGE_LINE: &[u8] =
    b"  what():  boost::filesystem::remove: Directory not empty [system:39]: \"3D\"";
pub(crate) const MARKER_FILE: &str = "oracle-incident.json";
pub(crate) const MAX_NATIVE_ATTEMPTS: usize = 3;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Detection {
    pub(crate) signal: i32,
}

#[derive(Debug, Clone)]
pub(crate) struct AttemptResult<T> {
    pub(crate) value: T,
    pub(crate) pid: u32,
    pub(crate) signal: Option<i32>,
    pub(crate) exit_code: Option<i32>,
    pub(crate) stdout: Vec<u8>,
    pub(crate) stderr: Vec<u8>,
}

#[derive(Debug)]
pub(crate) struct RunSuccess<T> {
    pub(crate) value: T,
    pub(crate) attempt: usize,
    pub(crate) attempt_root: PathBuf,
    pub(crate) signal: Option<i32>,
    pub(crate) exit_code: Option<i32>,
    pub(crate) stdout: Vec<u8>,
    pub(crate) stderr: Vec<u8>,
}

#[derive(Debug)]
pub(crate) enum RunError<T> {
    Setup {
        attempt: usize,
        detail: String,
    },
    Exhausted {
        last: AttemptResult<T>,
        marker: PathBuf,
    },
}

pub(crate) struct RunConfig<'a> {
    pub(crate) artifact_dir: &'a Path,
    pub(crate) source_cwd: &'a Path,
    pub(crate) args: &'a [OsString],
    pub(crate) test: &'a str,
    pub(crate) lane: &'a str,
}

struct AttemptRecord {
    attempt: usize,
    incident: bool,
    signal: Option<i32>,
    exit_code: Option<i32>,
    leftover_backup_path: Option<String>,
    outcome: &'static str,
}

pub(crate) fn terminating_signal(status: &ExitStatus) -> Option<i32> {
    #[cfg(unix)]
    {
        use std::os::unix::process::ExitStatusExt;
        if status.code().is_none() {
            status.signal()
        } else {
            None
        }
    }
    #[cfg(not(unix))]
    {
        let _ = status;
        None
    }
}

pub(crate) fn detect(signal: Option<i32>, stderr: &[u8]) -> Option<Detection> {
    if signal != Some(6) {
        return None;
    }
    let mut saw_exception = false;
    let mut saw_message = false;
    for line in stderr.split(|byte| *byte == b'\n') {
        if line == ABORT_EXCEPTION_LINE {
            saw_exception = true;
        } else if line == ABORT_MESSAGE_LINE {
            saw_message = true;
        }
    }
    (saw_exception && saw_message).then_some(Detection { signal: 6 })
}

pub(crate) fn test_name() -> String {
    if let Some(name) = std::thread::current().name() {
        return name.to_owned();
    }
    std::env::args()
        .skip(1)
        .find(|arg| arg.contains("::"))
        .unwrap_or_else(|| "unknown".to_owned())
}

pub(crate) fn lane() -> String {
    match std::env::var("ARES_PARITY_LANE").as_deref() {
        Ok("seeded") => "seeded".to_owned(),
        Ok("official") => "official".to_owned(),
        _ if std::env::var("ARES_PARITY_SEEDED_REFERENCE").as_deref() == Ok("1") => {
            "seeded".to_owned()
        }
        _ => "official".to_owned(),
    }
}

pub(crate) fn find_backup_path(tmp_root: &Path, pid: u32) -> Option<PathBuf> {
    let needle = format!("#{pid}#");
    let mut stack = vec![tmp_root.to_path_buf()];
    let mut matches = Vec::new();
    while let Some(directory) = stack.pop() {
        let Ok(entries) = fs::read_dir(&directory) else {
            continue;
        };
        for entry in entries.flatten() {
            let Ok(file_type) = entry.file_type() else {
                continue;
            };
            if !file_type.is_dir() {
                continue;
            }
            let path = entry.path();
            if path
                .file_name()
                .and_then(|name| name.to_str())
                .is_some_and(|name| name.contains(&needle))
            {
                matches.push(path.clone());
            }
            stack.push(path);
        }
    }
    matches.sort();
    matches.into_iter().next()
}
pub(crate) struct IncidentLine<'a> {
    pub(crate) test: &'a str,
    pub(crate) lane: &'a str,
    pub(crate) attempt: usize,
    pub(crate) next_attempt: Option<usize>,
    pub(crate) outcome: &'a str,
    pub(crate) signal: Option<i32>,
    pub(crate) exit_code: Option<i32>,
    pub(crate) leftover_backup_path: Option<&'a Path>,
}

pub(crate) fn incident_line(line: IncidentLine<'_>) -> String {
    let next = line
        .next_attempt
        .map_or_else(|| "none".to_owned(), |value| value.to_string());
    let signal = line
        .signal
        .map_or_else(|| "none".to_owned(), |value| value.to_string());
    let exit = line
        .exit_code
        .map_or_else(|| "none".to_owned(), |value| value.to_string());
    let leftover = line
        .leftover_backup_path
        .map_or_else(|| "none".to_owned(), |path| path.display().to_string());
    format!(
        "ORACLE_INCIDENT test={} lane={} attempt={} next_attempt={next} outcome={} signal={signal} exit_code={exit} leftover_backup_path={leftover}",
        line.test, line.lane, line.attempt, line.outcome
    )
}

#[cfg(target_os = "linux")]
pub(crate) fn exhausted_panic<T>(
    test: &str,
    lane: &str,
    last: &AttemptResult<T>,
    marker: &Path,
) -> ! {
    let leftover = fs::read(marker)
        .ok()
        .and_then(|bytes| serde_json::from_slice::<serde_json::Value>(&bytes).ok())
        .and_then(|marker| {
            marker["attempts"]
                .as_array()
                .and_then(|attempts| attempts.last())
                .and_then(|attempt| attempt["leftover_backup_path"].as_str())
                .map(str::to_owned)
        });
    let line = incident_line(IncidentLine {
        test,
        lane,
        attempt: MAX_NATIVE_ATTEMPTS,
        next_attempt: None,
        outcome: "exhausted",
        signal: last.signal,
        exit_code: last.exit_code,
        leftover_backup_path: leftover.as_deref().map(Path::new),
    });
    let stderr = String::from_utf8_lossy(&last.stderr);
    panic!("{line} marker={} stderr={stderr}", marker.display());
}

fn persist_attempt<T>(root: &Path, attempt: usize, run: &AttemptResult<T>) -> Result<(), String> {
    fs::write(root.join("stdout"), &run.stdout)
        .map_err(|error| format!("write attempt stdout {root:?}: {error}"))?;
    fs::write(root.join("stderr"), &run.stderr)
        .map_err(|error| format!("write attempt stderr {root:?}: {error}"))?;
    let status = serde_json::json!({
        "attempt": attempt,
        "pid": run.pid,
        "signal": run.signal,
        "exit_code": run.exit_code,
        "stdout_bytes": run.stdout.len(),
        "stderr_bytes": run.stderr.len(),
    });
    fs::write(
        root.join("attempt.json"),
        serde_json::to_vec_pretty(&status)
            .map_err(|error| format!("serialize attempt status: {error}"))?,
    )
    .map_err(|error| format!("write attempt status {root:?}: {error}"))
}

fn write_marker(
    path: &Path,
    test: &str,
    lane: &str,
    records: &[AttemptRecord],
) -> Result<(), String> {
    let attempts: Vec<serde_json::Value> = records
        .iter()
        .map(|record| {
            serde_json::json!({
                "attempt": record.attempt,
                "incident": record.incident,
                "signal": record.signal,
                "exit_code": record.exit_code,
                "leftover_backup_path": record.leftover_backup_path,
                "outcome": record.outcome,
            })
        })
        .collect();
    let marker = serde_json::json!({
        "schema": "native-cleanup-abort-rerun-v1",
        "test": test,
        "lane": lane,
        "max_attempts": MAX_NATIVE_ATTEMPTS,
        "attempts": attempts,
    });
    let bytes = serde_json::to_vec_pretty(&marker)
        .map_err(|error| format!("serialize oracle incident marker: {error}"))?;
    fs::write(path, bytes)
        .map_err(|error| format!("write oracle incident marker {path:?}: {error}"))
}

fn reset_capture(artifact_dir: &Path) -> Result<(), String> {
    let marker = artifact_dir.join(MARKER_FILE);
    match fs::remove_file(&marker) {
        Ok(()) => {}
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
        Err(error) => {
            return Err(format!(
                "remove old oracle incident marker {marker:?}: {error}"
            ));
        }
    }
    let attempts = artifact_dir.join("attempts");
    match fs::remove_dir_all(&attempts) {
        Ok(()) => {}
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
        Err(error) => return Err(format!("clear old attempt sandboxes {attempts:?}: {error}")),
    }
    Ok(())
}

pub(crate) fn run_capped<T>(
    config: &RunConfig<'_>,
    mut execute: impl FnMut(&AttemptPlan, usize) -> AttemptResult<T>,
) -> Result<RunSuccess<T>, RunError<T>> {
    if let Err(detail) = reset_capture(config.artifact_dir) {
        return Err(RunError::Setup { attempt: 1, detail });
    }
    let marker_path = config.artifact_dir.join(MARKER_FILE);
    let mut records = Vec::new();
    for attempt_number in 1..=MAX_NATIVE_ATTEMPTS {
        let root = config
            .artifact_dir
            .join("attempts")
            .join(format!("attempt-{attempt_number}"));
        let plan = match AttemptPlan::create(config.args, config.source_cwd, &root) {
            Ok(plan) => plan,
            Err(detail) => {
                return Err(RunError::Setup {
                    attempt: attempt_number,
                    detail,
                });
            }
        };
        let run = execute(&plan, attempt_number);
        if let Err(detail) = persist_attempt(&plan.root, attempt_number, &run) {
            return Err(RunError::Setup {
                attempt: attempt_number,
                detail,
            });
        }
        if let Some(detection) = detect(run.signal, &run.stderr) {
            let backup = find_backup_path(&plan.tmp, run.pid);
            let exhausted = attempt_number == MAX_NATIVE_ATTEMPTS;
            let outcome = if exhausted { "exhausted" } else { "rerun" };
            let next_attempt = (!exhausted).then_some(attempt_number + 1);
            records.push(AttemptRecord {
                attempt: attempt_number,
                incident: true,
                signal: Some(detection.signal),
                exit_code: run.exit_code,
                leftover_backup_path: backup.as_ref().map(|path| path.display().to_string()),
                outcome,
            });
            let line = incident_line(IncidentLine {
                test: config.test,
                lane: config.lane,
                attempt: attempt_number,
                next_attempt,
                outcome,
                signal: Some(detection.signal),
                exit_code: run.exit_code,
                leftover_backup_path: backup.as_deref(),
            });
            eprintln!("{line}");
            if let Err(detail) = write_marker(&marker_path, config.test, config.lane, &records) {
                return Err(RunError::Setup {
                    attempt: attempt_number,
                    detail,
                });
            }
            if exhausted {
                return Err(RunError::Exhausted {
                    last: run,
                    marker: marker_path,
                });
            }
            continue;
        }
        records.push(AttemptRecord {
            attempt: attempt_number,
            incident: false,
            signal: run.signal,
            exit_code: run.exit_code,
            leftover_backup_path: None,
            outcome: "complete",
        });
        if records.iter().any(|record| record.incident)
            && let Err(detail) = write_marker(&marker_path, config.test, config.lane, &records)
        {
            return Err(RunError::Setup {
                attempt: attempt_number,
                detail,
            });
        }
        let attempt_root = plan.root.clone();
        if let Err(detail) = plan.materialize() {
            return Err(RunError::Setup {
                attempt: attempt_number,
                detail,
            });
        }
        return Ok(RunSuccess {
            value: run.value,
            attempt: attempt_number,
            attempt_root,
            signal: run.signal,
            exit_code: run.exit_code,
            stdout: run.stdout,
            stderr: run.stderr,
        });
    }
    unreachable!()
}

#[cfg(test)]
#[path = "native_cleanup_abort_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "native_cleanup_attempt_tests.rs"]
mod attempt_tests;
