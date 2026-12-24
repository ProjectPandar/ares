use std::{
    path::{Path, PathBuf},
    sync::Arc,
};

use ares_core::{CliPresetProject, SliceError, SlicerContext};

use crate::failure::{CliFailure, mixed_filament_load_failure, slice_error_to_failure};

/// The saved first 3MF opened once by the shared CLI admission step.
pub(super) struct Admission {
    project: Option<CliPresetProject>,
}

impl Admission {
    pub(super) fn none() -> Self {
        Self { project: None }
    }

    pub(super) fn take(&mut self) -> Option<CliPresetProject> {
        self.project.take()
    }

    pub(super) fn take_with_bytes(&mut self) -> (Option<Arc<Vec<u8>>>, Option<CliPresetProject>) {
        match self.project.take() {
            Some(project) => {
                let bytes = project.shared_input();
                (Some(bytes), Some(project))
            }
            None => (None, None),
        }
    }

    pub(super) fn take_saved_with_bytes(
        &mut self,
    ) -> (Option<Arc<Vec<u8>>>, Option<CliPresetProject>) {
        if self
            .project
            .as_ref()
            .is_some_and(|project| !project.is_plain_3mf())
        {
            self.take_with_bytes()
        } else {
            (None, None)
        }
    }
}

/// One shared CLI admission for the first positional saved 3MF: version and
/// normative post_process are checked before the `inherits_group` warning,
/// and the mixed-slot gate runs before any transform, action or plate pick.
pub(super) fn admit_direct(args: &crate::args::DirectSliceArgs) -> Result<Admission, CliFailure> {
    let report = args
        .outputdir
        .as_deref()
        .unwrap_or_else(|| Path::new("."))
        .join("result.json");
    admit(
        &args.inputs,
        args.allow_newer_file,
        args.project_actions.normative_check,
        Some(&report),
    )
}

pub(super) fn admit_slice(args: &crate::SliceArgs) -> Result<Admission, CliFailure> {
    admit(
        &args.inputs,
        args.allow_newer_file,
        args.project_actions.normative_check,
        Some(args.output()),
    )
}

pub(super) fn admit(
    inputs: &[PathBuf],
    allow_newer_file: bool,
    normative_check: bool,
    report: Option<&Path>,
) -> Result<Admission, CliFailure> {
    let Some(first) = inputs.first() else {
        return Ok(Admission::none());
    };
    if !first
        .extension()
        .and_then(|ext| ext.to_str())
        .is_some_and(|ext| ext.eq_ignore_ascii_case("3mf"))
    {
        return Ok(Admission::none());
    }
    let bytes = match std::fs::read(first) {
        Ok(bytes) => bytes,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            let failure = CliFailure::missing_input(
                first,
                #[cfg(target_os = "linux")]
                report.unwrap_or_else(|| Path::new("result.json")),
            );
            return report_failure(failure, report);
        }
        Err(_) => return Ok(Admission::none()),
    };
    let project = match CliPresetProject::open_3mf(bytes, allow_newer_file) {
        Ok(project) => project,
        Err(error) => {
            let path = report.unwrap_or_else(|| Path::new("result.json"));
            let failure = match error {
                SliceError::ModelRead(_) => CliFailure::invalid_model_input(
                    first,
                    #[cfg(target_os = "linux")]
                    path,
                ),
                error => slice_error_to_failure(
                    error,
                    path,
                    #[cfg(target_os = "linux")]
                    0,
                ),
            };
            return report_failure(failure, report);
        }
    };
    let context = SlicerContext::new(0).with_normative_check(normative_check);
    if let Err(error) = project.check_post_process(&context) {
        return refuse(error, report, None);
    }
    crate::positional_warnings::report_mixed_load_warning(project.mixed_load_warning());
    if let Err(error) = project.check_mixed_filament_load() {
        let upward = match project.upward_source() {
            Ok(source) => crate::compatible_machine::export_upward(source, None)?,
            Err(error) => return refuse(error, report, None),
        };
        return refuse(error, report, Some(upward));
    }
    Ok(Admission {
        project: Some(project),
    })
}

fn refuse(
    error: ares_core::SliceError,
    report: Option<&Path>,
    upward: Option<Vec<String>>,
) -> Result<Admission, CliFailure> {
    let path = report.unwrap_or_else(|| Path::new("result.json"));
    let failure = match upward {
        Some(upward) => mixed_filament_load_failure(error, path, upward),
        None => slice_error_to_failure(
            error,
            path,
            #[cfg(target_os = "linux")]
            0,
        ),
    };
    report_failure(failure, report)
}

fn report_failure(failure: CliFailure, report: Option<&Path>) -> Result<Admission, CliFailure> {
    match report {
        Some(_) => Err(failure),
        None => failure.report_without_result(),
    }
}
