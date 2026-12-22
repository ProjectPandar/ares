use crate::args::DirectSliceArgs;

#[cfg(target_os = "linux")]
pub(super) type Progress = crate::progress_pipe::ProgressPipe;

#[cfg(not(target_os = "linux"))]
pub(super) struct Progress;

#[cfg(target_os = "linux")]
pub(super) fn start(args: &DirectSliceArgs) -> Progress {
    Progress::start_project(args)
}

#[cfg(not(target_os = "linux"))]
pub(super) fn start(_: &DirectSliceArgs) -> Progress {
    Progress
}

#[cfg(not(target_os = "linux"))]
impl Progress {
    pub(super) fn loading_finished(&self) {}
    pub(super) fn export_milestones(&self) {}
    pub(super) fn finish_project(&self) {}
}
