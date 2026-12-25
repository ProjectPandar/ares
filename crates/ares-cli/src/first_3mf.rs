use std::{
    path::{Path, PathBuf},
    sync::Arc,
};

use ares_core::{CliModel, CliPresetProject, SliceError, SlicerContext};

use crate::{
    args::DirectSliceArgs,
    failure::{
        CliFailure, mixed_filament_load_failure, preset_stage_failure, slice_error_to_failure,
    },
    preset_sources::{ExportPresets, as_load_settings_files},
};

mod models;
pub(super) use models::{LoadedInput, load_input_model};
use models::{input_name, read_input};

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

    /// `OrcaSlicer.cpp:1724-1998`: report every admitted positional 3MF's load
    /// substitutions in argument order before presets or actions run.
    pub(super) fn record_warnings(&self, report: &Path, warnings: &mut crate::PositionalWarnings) {
        for (index, input) in self.inputs.iter().enumerate() {
            let substitutions = if index == 0 {
                self.project
                    .as_ref()
                    .map(CliPresetProject::substitutions)
                    .or_else(|| input.model.as_ref().map(CliModel::substitutions))
                    .unwrap_or_default()
            } else {
                input
                    .model
                    .as_ref()
                    .map(CliModel::substitutions)
                    .unwrap_or_default()
            };
            warnings.record(&input.path, report, substitutions);
        }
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
        (selection, report, mut diagnostics): (
            Option<u32>,
            &Path,
            Option<&mut crate::diagnostics::DiagnosticLog>,
        ),
        supported: impl Fn(&Path) -> Result<(), CliFailure>,
        mut loaded: impl FnMut(
            usize,
            bool,
            Option<&mut crate::diagnostics::DiagnosticLog>,
        ) -> Result<(), CliFailure>,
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
                    loaded(index, model.is_some(), diagnostics.as_deref_mut())?;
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

    /// `OrcaSlicer.cpp:4228-4242`: the mixed slots are checked after every input is loaded.
    pub(super) fn check_mixed_slots(self, report: Option<&Path>) -> Result<Self, CliFailure> {
        let Some(project) = &self.project else {
            return Ok(self);
        };
        let Err(error) = project.check_mixed_filament_load() else {
            return Ok(self);
        };
        let upward = crate::compatible_machine::project_upward(project, None)?;
        let path = report.unwrap_or_else(|| Path::new("result.json"));
        report_failure(mixed_filament_load_failure(error, path, upward), report)
    }

    /// The loaded models, a saved first project already merged with the loaded presets.
    pub(super) fn take_models(
        &mut self,
        args: &mut DirectSliceArgs,
        report: &Path,
        presets: Option<&ExportPresets>,
    ) -> Result<Vec<CliModel>, CliFailure> {
        self.take_models_with_first(None, args, report, presets)
    }

    pub(super) fn take_models_with_first(
        &mut self,
        first_model: Option<CliModel>,
        args: &mut DirectSliceArgs,
        report: &Path,
        presets: Option<&ExportPresets>,
    ) -> Result<Vec<CliModel>, CliFailure> {
        let mut models = Vec::with_capacity(self.inputs.len());
        let project = self.project.take();
        let mut inputs = self.take_inputs().into_iter();
        if let Some(model) = first_model {
            let _ = inputs.next();
            models.push(model);
        } else if let Some(project) = project {
            let Some(first) = inputs.next() else {
                return Ok(models);
            };
            let plain = project.is_plain_3mf();
            let filename = first.filename;
            let project = match presets.filter(|_| !plain) {
                Some(presets) => {
                    let settings = as_load_settings_files(&presets.settings);
                    let filaments = as_load_settings_files(&presets.filaments);
                    let request = presets.request(&settings, &filaments, &args.print_overrides);
                    project
                        .into_refreshed_project(&request, None, None)
                        .map(Some)
                }
                None => project.into_project(),
            }
            .map_err(|error| preset_stage_failure(error, &mut args.diagnostics, report))?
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
        for input in inputs {
            models.push(input.into_model(report)?);
        }
        Ok(models)
    }

    /// The models of the inputs after the first.
    pub(super) fn take_later_models(&mut self, report: &Path) -> Result<Vec<CliModel>, CliFailure> {
        self.take_inputs()
            .into_iter()
            .skip(1)
            .map(|input| input.into_model(report))
            .collect()
    }
}

/// One shared CLI admission for the first positional saved 3MF: version and
/// normative post_process are checked before the `inherits_group` warning,
/// and the mixed-slot gate runs after the later inputs are loaded and before
/// any transform, action or plate pick.
pub(super) fn admit_direct(args: &mut DirectSliceArgs) -> Result<Admission, CliFailure> {
    let report = args
        .outputdir
        .as_deref()
        .unwrap_or_else(|| Path::new("."))
        .join("result.json");
    crate::direct_stl::clone_objects::admit(args, &report)?;
    let filament_ids = crate::direct_stl::filament_ids::admit(args, &report)?;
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
        admit(
            &args.inputs,
            args.allow_newer_file,
            args.project_actions.normative_check,
            Some(&report),
        )?
    } else {
        Admission::none()
    };
    let selection = args
        .selection
        .and_then(|selection| u32::try_from(selection).ok());
    admission.load_inputs(
        &args.inputs,
        (selection, &report, Some(&mut args.diagnostics)),
        |_| Ok(()),
        |index, known, diagnostics| {
            if !known {
                models::refuse_unknown_format(
                    &args.inputs[index],
                    args.selection.is_some(),
                    &report,
                )?;
            }
            // OrcaSlicer.cpp:1928-1947 checks both options as each file is read.
            filament_ids.slot(index, &report)?;
            let mut silent = crate::diagnostics::DiagnosticLog::silent();
            let diagnostics = diagnostics.unwrap_or(&mut silent);
            crate::direct_stl::clone_objects::count(
                (&args.clone_objects, index),
                diagnostics,
                &report,
            )?;
            Ok(())
        },
    )?;
    admission.check_mixed_slots(Some(&report))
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
    )?;
    if exports || args.inputs.len() > 1 {
        let selection = args.selection.and_then(|plate| u32::try_from(plate).ok());
        admission.load_inputs(
            &args.inputs,
            (selection, report, None),
            |path| {
                if !exports {
                    crate::project_checks::ensure_supported_input(path)?;
                }
                Ok(())
            },
            |_, _, _| Ok(()),
        )?;
    }
    admission.check_mixed_slots(Some(report))
}

pub(super) fn admit(
    inputs: &[PathBuf],
    allow_newer_file: bool,
    normative_check: bool,
    report: Option<&Path>,
) -> Result<Admission, CliFailure> {
    admit_first(inputs, (allow_newer_file, normative_check, false), report)
}

fn admit_first(
    inputs: &[PathBuf],
    (allow_newer_file, normative_check, legacy_model_read): (bool, bool, bool),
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
    let filename = first
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or_default();
    // Model.cpp:500-501 refuses an empty model before OrcaSlicer.cpp:1777 reads its version.
    let empty_model = |path: &Path| {
        CliFailure::empty_selected_import(first, path, SliceError::EmptySelectedPlate)
    };
    let bytes = Arc::new(bytes);
    let mut project =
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
                let path = report.unwrap_or_else(|| Path::new("result.json"));
                let failure = models::open_3mf_failure(
                    error,
                    (first, path, filename),
                    (&bytes, legacy_model_read),
                );
                return report_failure(failure, report);
            }
        };
    if inputs.len() > 1 {
        project.followed_by_input();
    }
    let context = SlicerContext::new(0).with_normative_check(normative_check);
    if let Err(error) = project.check_post_process(&context) {
        let path = report.unwrap_or_else(|| Path::new("result.json"));
        let failure = slice_error_to_failure(
            error,
            path,
            #[cfg(target_os = "linux")]
            0,
        );
        return report_failure(failure, report);
    }
    crate::positional_warnings::report_mixed_load_warning(project.mixed_load_warning());
    Ok(Admission {
        project: Some(project),
        inputs: Vec::new(),
    })
}

fn report_failure(failure: CliFailure, report: Option<&Path>) -> Result<Admission, CliFailure> {
    match report {
        Some(_) => Err(failure),
        None => failure.report_without_result(),
    }
}
