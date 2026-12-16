use std::{
    fs,
    path::{Path, PathBuf},
    process::ExitStatus,
};

const ABORT_EXCEPTION_LINE: &[u8] =
    b"terminate called after throwing an instance of 'boost::filesystem::filesystem_error'";
const ABORT_MESSAGE_LINE: &[u8] =
    b"  what():  boost::filesystem::remove: Directory not empty [system:39]: \"3D\"";
const MARKER_FILE: &str = "oracle-incident.json";

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Detection {
    pub(crate) signal: i32,
    pub(crate) return_code: Option<i32>,
    pub(crate) reconstructed_code: Option<i32>,
    pub(crate) stdout: Vec<u8>,
    pub(crate) stderr: Vec<u8>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Handled {
    pub(crate) detection: Detection,
    pub(crate) backup_path: Option<PathBuf>,
    pub(crate) line: String,
}

pub(crate) struct RecordInput<'a> {
    pub(crate) artifact_dir: &'a Path,
    pub(crate) tmp_root: &'a Path,
    pub(crate) pid: u32,
    pub(crate) signal: Option<i32>,
    pub(crate) stdout: &'a [u8],
    pub(crate) stderr: &'a [u8],
}

pub(crate) struct ProcessRecord<'a> {
    pub(crate) artifact_dir: &'a Path,
    pub(crate) tmp_root: &'a Path,
    pub(crate) pid: u32,
    pub(crate) status: &'a ExitStatus,
    pub(crate) stdout: &'a [u8],
    pub(crate) stderr: &'a [u8],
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

pub(crate) fn detect(signal: Option<i32>, stdout: &[u8], stderr: &[u8]) -> Option<Detection> {
    if signal != Some(6) {
        return None;
    }
    let mut residual_stderr = Vec::with_capacity(stderr.len());
    let mut saw_exception = false;
    let mut saw_message = false;
    for line in stderr.split_inclusive(|byte| *byte == b'\n') {
        let content = line.strip_suffix(b"\n").unwrap_or(line);
        if content == ABORT_EXCEPTION_LINE {
            saw_exception = true;
            continue;
        }
        if content == ABORT_MESSAGE_LINE {
            saw_message = true;
            continue;
        }
        residual_stderr.extend_from_slice(line);
    }
    if !(saw_exception && saw_message) {
        return None;
    }
    let (prefix, last_line) = last_line(stdout);
    if let Some(return_code) = parse_return_code(last_line) {
        return Some(Detection {
            signal: 6,
            return_code: Some(return_code),
            reconstructed_code: Some(return_code & 0xff),
            stdout: prefix.to_vec(),
            stderr: residual_stderr,
        });
    }
    Some(Detection {
        signal: 6,
        return_code: None,
        reconstructed_code: None,
        stdout: stdout.to_vec(),
        stderr: residual_stderr,
    })
}

fn last_line(stdout: &[u8]) -> (&[u8], &[u8]) {
    let without_newline = stdout.strip_suffix(b"\n").unwrap_or(stdout);
    match without_newline.iter().rposition(|byte| *byte == b'\n') {
        Some(index) => (&without_newline[..=index], &without_newline[index + 1..]),
        None => (&[], without_newline),
    }
}

fn parse_return_code(line: &[u8]) -> Option<i32> {
    let line = std::str::from_utf8(line).ok()?;
    let value = line
        .strip_prefix("run found error, return ")?
        .strip_suffix(", exit...")?;
    let digits = value.strip_prefix('-').unwrap_or(value);
    if digits.is_empty() || !digits.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    let code = value.parse::<i32>().ok()?;
    (code.to_string() == value).then_some(code)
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

pub(crate) fn record(input: RecordInput<'_>) -> Option<Handled> {
    let detection = detect(input.signal, input.stdout, input.stderr)?;
    let backup_path = find_backup_path(input.tmp_root, input.pid);
    let marker = serde_json::json!({
        "signal": detection.signal,
        "return_code": detection.return_code,
        "reconstructed_code": detection.reconstructed_code,
        "leftover_backup_path": backup_path.as_ref().map(|path| path.display().to_string()),
    });
    fs::write(
        input.artifact_dir.join(MARKER_FILE),
        serde_json::to_vec_pretty(&marker).expect("serialize oracle incident marker"),
    )
    .expect("write oracle incident marker");
    let return_code = detection
        .return_code
        .map_or_else(|| "missing".to_owned(), |code| code.to_string());
    let reconstructed = detection
        .reconstructed_code
        .map_or_else(|| "missing".to_owned(), |code| code.to_string());
    let leftover = backup_path
        .as_ref()
        .map_or_else(|| "none".to_owned(), |path| path.display().to_string());
    let line = format!(
        "ORACLE_INCIDENT signal={} return_code={} reconstructed_code={} leftover_backup_path={}",
        detection.signal, return_code, reconstructed, leftover
    );
    Some(Handled {
        detection,
        backup_path,
        line,
    })
}

pub(crate) fn record_process(input: ProcessRecord<'_>) -> Option<Handled> {
    record(RecordInput {
        artifact_dir: input.artifact_dir,
        tmp_root: input.tmp_root,
        pid: input.pid,
        signal: terminating_signal(input.status),
        stdout: input.stdout,
        stderr: input.stderr,
    })
}

#[cfg(test)]
#[path = "native_cleanup_abort_tests.rs"]
mod tests;
