use std::{
    path::{Path, PathBuf},
    sync::Arc,
};

use ares_core::{CliModel, CliPresetProject, SliceError, SlicerContext};

use crate::failure::{CliFailure, mixed_filament_load_failure, slice_error_to_failure};

mod models;
use models::{input_name, is_unopenable_3mf, load_input_model, read_input};

/// One positional input loaded once by admission.
pub(super) struct LoadedInput {
    pub(super) path: PathBuf,
    pub(super) filename: String,
    pub(super) bytes: Arc<Vec<u8>>,
    pub(super) model: Option<CliModel>,
}

/// The saved first 3MF and all positional inputs loaded once by the shared
/// CLI admission step (`OrcaSlicer.cpp:1724-2002`).
pub(super) struct Admission {
    project: Option<CliPresetProject>,
    inputs: Vec<LoadedInput>,
}

impl Admission {
    pub(super) fn none() -> Self {
        Self {
            project: None,
            inputs: Vec::new(),
        }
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

    pub(super) fn project(&self) -> Option<&CliPresetProject> {
        self.project.as_ref()
    }

    /// The loaded inputs. A second action of the run gets the shared bytes without a model.
    pub(super) fn take_inputs(&mut self) -> Vec<LoadedInput> {
        self.inputs
            .iter_mut()
            .map(|input| LoadedInput {
                path: input.path.clone(),
                filename: input.filename.clone(),
                bytes: Arc::clone(&input.bytes),
                model: input.model.take(),
            })
            .collect()
    }

    /// `OrcaSlicer.cpp:1724-1740`: check and load one file before looking at the next.
    fn load_inputs(
        &mut self,
        inputs: &[PathBuf],
        (selection, report): (Option<u32>, &Path),
        mut diagnostics: Option<&mut crate::diagnostics::DiagnosticLog>,
        supported: impl Fn(&Path) -> Result<(), CliFailure>,
    ) -> Result<(), CliFailure> {
        for (index, path) in inputs.iter().enumerate() {
            let opened = self.project.as_ref().filter(|_| index == 0);
            let (bytes, model) = match opened {
                Some(project) => (project.shared_input(), None),
                None => {
                    let bytes = read_input(path, report)?;
                    supported(path)?;
                    let model = load_input_model(
                        (path, &bytes),
                        (index == 0, selection),
                        report,
                        diagnostics.as_deref_mut(),
                    )?;
                    (Arc::new(bytes), model)
                }
            };
            self.inputs.push(LoadedInput {
                path: path.clone(),
                filename: input_name(path),
                bytes,
                model,
            });
        }
        Ok(())
    }

    pub(super) fn take_models(&mut self, report: &Path) -> Result<Vec<CliModel>, CliFailure> {
        self.take_models_with_first(None, report)
    }

    pub(super) fn take_models_with_first(
        &mut self,
        first_model: Option<CliModel>,
        report: &Path,
    ) -> Result<Vec<CliModel>, CliFailure> {
        let mut models = Vec::with_capacity(self.inputs.len());
        let project = self.project.take();
        let mut inputs = self.take_inputs().into_iter().enumerate();
        if let Some(model) = first_model {
            let _ = inputs.next();
            models.push(model);
        } else if let Some(project) = project {
            let Some((_, first)) = inputs.next() else {
                return Ok(models);
            };
            let plain = project.is_plain_3mf();
            let filename = first.filename;
            let project = project
                .into_project()
                .map_err(|error| {
                    slice_error_to_failure(
                        error,
                        report,
                        #[cfg(target_os = "linux")]
                        0,
                    )
                })?
                .ok_or_else(|| {
                    CliFailure::invalid_model_input(
                        &first.path,
                        #[cfg(target_os = "linux")]
                        report,
                    )
                })?;
            models.push(if plain {
                CliModel::plain_from_project(project, &filename)
            } else {
                CliModel::Saved(Box::new(project))
            });
        }
        for (index, input) in inputs {
            let model = match input.model {
                Some(model) => model,
                // A later action in a multi-action run reloads positional input 0
                // after an earlier action consumed `self.project` (OrcaSlicer.cpp:1759).
                None => load_input_model(
                    (&input.path, &input.bytes),
                    (index == 0, None),
                    report,
                    None,
                )?
                .ok_or_else(|| {
                    CliFailure::invalid_model_input(
                        &input.path,
                        #[cfg(target_os = "linux")]
                        report,
                    )
                })?,
            };
            models.push(model);
        }
        Ok(models)
    }
}

/// One shared CLI admission for the first positional saved 3MF: version and
/// normative post_process are checked before the `inherits_group` warning,
/// and the mixed-slot gate runs before any transform, action or plate pick.
pub(super) fn admit_direct(
    args: &mut crate::args::DirectSliceArgs,
) -> Result<Admission, CliFailure> {
    let report = args
        .outputdir
        .as_deref()
        .unwrap_or_else(|| Path::new("."))
        .join("result.json");
    crate::direct_stl::clone_objects::admit(args, &report)?;
    let _ = crate::direct_stl::filament_ids::admit(args, &report)?;
    let first_is_3mf = args
        .inputs
        .first()
        .and_then(|path| path.extension())
        .and_then(|ext| ext.to_str())
        .is_some_and(|ext| ext.eq_ignore_ascii_case("3mf"));
    let mut admission = if first_is_3mf {
        if args.inputs[0].exists() {
            crate::direct_stl::clone_objects::reject_first_3mf(args, &report)?;
        }
        admit_first(
            &args.inputs,
            (
                args.allow_newer_file,
                args.project_actions.normative_check,
                false,
            ),
            Some(&report),
            Some(&mut args.diagnostics),
        )?
    } else {
        Admission::none()
    };
    let selection = args
        .selection
        .and_then(|selection| u32::try_from(selection).ok());
    admission.load_inputs(
        &args.inputs,
        (selection, &report),
        Some(&mut args.diagnostics),
        |_| Ok(()),
    )?;
    Ok(admission)
}

pub(super) fn admit_slice(args: &crate::SliceArgs) -> Result<Admission, CliFailure> {
    if args.options.is_some() {
        return Ok(Admission::none());
    }
    let report = args.outputdir.as_ref().map(|dir| dir.join("result.json"));
    let report = report.as_deref().unwrap_or_else(|| args.output());
    let exports = crate::export_stl::requested(args);
    let legacy_model_read = args.selection.is_none() && !exports && args.inputs.len() == 1;
    let mut admission = admit_first(
        &args.inputs,
        (
            args.allow_newer_file,
            args.project_actions.normative_check,
            legacy_model_read,
        ),
        Some(report),
        None,
    )?;
    if exports || args.inputs.len() > 1 {
        let selection = args.selection.and_then(|plate| u32::try_from(plate).ok());
        admission.load_inputs(&args.inputs, (selection, report), None, |path| {
            if !exports {
                crate::project_checks::ensure_supported_input(path)?;
            }
            Ok(())
        })?;
    }
    Ok(admission)
}

pub(super) fn admit(
    inputs: &[PathBuf],
    allow_newer_file: bool,
    normative_check: bool,
    report: Option<&Path>,
) -> Result<Admission, CliFailure> {
    admit_first(
        inputs,
        (allow_newer_file, normative_check, false),
        report,
        None,
    )
}

fn admit_first(
    inputs: &[PathBuf],
    (allow_newer_file, normative_check, legacy_model_read): (bool, bool, bool),
    report: Option<&Path>,
    diagnostics: Option<&mut crate::diagnostics::DiagnosticLog>,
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
    let filename = first
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or_default();
    // Model.cpp:500-501 refuses an empty model before OrcaSlicer.cpp:1777 reads its version.
    let empty_model = |path: &Path| {
        CliFailure::empty_selected_import(first, path, SliceError::EmptySelectedPlate)
    };
    let bytes = Arc::new(bytes);
    let project =
        match CliPresetProject::open_3mf_named(Arc::clone(&bytes), allow_newer_file, filename) {
            Ok(project)
                if project
                    .project()
                    .is_some_and(|project| project.objects().is_empty()) =>
            {
                let path = report.unwrap_or_else(|| Path::new("result.json"));
                return report_failure(empty_model(path), report);
            }
            Ok(project) => project,
            Err(error) => {
                if let Some(diagnostics) = diagnostics
                    && is_unopenable_3mf(&error)
                {
                    diagnostics.cannot_open_file(first);
                }
                let path = report.unwrap_or_else(|| Path::new("result.json"));
                let failure = match error {
                    SliceError::ModelRead(_) if !legacy_model_read => {
                        CliFailure::invalid_model_input(
                            first,
                            #[cfg(target_os = "linux")]
                            path,
                        )
                    }
                    SliceError::EmbeddedPresetIni(detail) => {
                        CliFailure::invalid_model_input_detail(
                            first,
                            #[cfg(target_os = "linux")]
                            path,
                            detail,
                        )
                    }
                    SliceError::FileVersionNotSupported
                        if ares_core::saved_project_is_empty(&bytes, filename) =>
                    {
                        empty_model(path)
                    }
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
    if let Some(diagnostics) = diagnostics
        && let Some(loaded) = project.project()
    {
        if let Some(reason) = loaded.embedded_settings_parse_error() {
            diagnostics.embedded_settings_parse_error(reason);
        }
        for _ in 0..loaded.failed_convex_hull_count() {
            diagnostics.convex_hull_failed();
        }
    }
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
        inputs: Vec::new(),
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
