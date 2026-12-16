use std::{
    path::{Path, PathBuf},
    process::ExitStatus,
};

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

pub(crate) fn terminating_signal(_status: &ExitStatus) -> Option<i32> {
    None
}

pub(crate) fn detect(_signal: Option<i32>, _stdout: &[u8], _stderr: &[u8]) -> Option<Detection> {
    None
}

pub(crate) fn find_backup_path(_tmp_root: &Path, _pid: u32) -> Option<PathBuf> {
    None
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

pub(crate) fn record(_input: RecordInput<'_>) -> Option<Handled> {
    None
}

pub(crate) fn record_process(_input: ProcessRecord<'_>) -> Option<Handled> {
    None
}

#[cfg(test)]
#[path = "native_cleanup_abort_tests.rs"]
mod tests;
