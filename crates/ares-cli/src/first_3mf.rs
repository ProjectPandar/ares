use std::{
    path::{Path, PathBuf},
    sync::Arc,
};

use ares_core::{CliModel, CliPresetProject, ImportedStl, SliceError, SlicerContext};

use crate::failure::{CliFailure, mixed_filament_load_failure, slice_error_to_failure};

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

    pub(super) fn is_open(&self) -> bool {
        self.project.is_some()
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

    pub(super) fn take_inputs(&mut self) -> Vec<LoadedInput> {
        std::mem::take(&mut self.inputs)
    }

    pub(super) fn take_models(&mut self, report: &Path) -> Result<Vec<CliModel>, CliFailure> {
        let mut models = Vec::with_capacity(self.inputs.len());
        let project = self.project.take();
        let mut inputs = self.inputs.drain(..);
        if let Some(project) = project {
            let Some(first) = inputs.next() else {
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
                CliModel::Plain(project.into_cli_plain_objects(&filename))
            } else {
                CliModel::Saved(Box::new(project))
            });
        }
        for input in inputs {
            let model = match input.model {
                Some(model) => model,
                None => load_input_model(&input.path, &input.bytes, false, None, report)?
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
    for (index, path) in args.inputs.iter().enumerate() {
        if index == 0 && first_is_3mf {
            let project = admission.project.as_ref().expect("first 3MF admitted");
            let filename = path
                .file_name()
                .and_then(|name| name.to_str())
                .unwrap_or("input.3mf")
                .to_owned();
            admission.inputs.push(LoadedInput {
                path: path.clone(),
                filename,
                bytes: project.shared_input(),
                model: None,
            });
            continue;
        }
        let bytes = match std::fs::read(path) {
            Ok(bytes) => Arc::new(bytes),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                return Err(CliFailure::missing_input(
                    path,
                    #[cfg(target_os = "linux")]
                    &report,
                ));
            }
            Err(_) => {
                return Err(CliFailure::invalid_model_input(
                    path,
                    #[cfg(target_os = "linux")]
                    &report,
                ));
            }
        };
        let model = load_input_model(path, &bytes, index == 0, selection, &report)?;
        if model.is_none() {
            return Err(CliFailure::invalid_model_input(
                path,
                #[cfg(target_os = "linux")]
                &report,
            )
            .with_stderr(format!(
                "{}: Unknown file format: input file must have .stl, .obj, or .amf(.xml) extension.\n",
                path.display()
            )));
        }
        let filename = path
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or("input.stl")
            .to_owned();
        admission.inputs.push(LoadedInput {
            path: path.clone(),
            filename,
            bytes,
            model,
        });
    }
    Ok(admission)
}

fn load_input_model(
    path: &Path,
    bytes: &[u8],
    first: bool,
    selection: Option<u32>,
    report: &Path,
) -> Result<Option<CliModel>, CliFailure> {
    let ext = crate::input_extension(path).unwrap_or_default();
    let filename = path
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or("input");
    let model = match ext.as_str() {
        "3mf" => CliModel::plain_3mf_selected(bytes, filename, first, selection),
        "stl" => ImportedStl::read(bytes, filename).map(|model| CliModel::Stl(Box::new(model))),
        "obj" => CliModel::obj_with_mtl(bytes, filename, |_, mtl| {
            crate::preset_sources::resolve_obj_mtl(path, mtl)
        }),
        "amf" => CliModel::amf(bytes, filename).map(|(model, _)| model),
        "drc" => CliModel::drc(bytes, filename),
        _ => return Ok(None),
    };
    match model {
        Ok(model) => Ok(Some(model)),
        Err(SliceError::FileListInvalidOrder) => Err(CliFailure::invalid_file_list_order(report)),
        Err(error) => Err(model_load_failure(path, &error, report, &ext)),
    }
}

fn model_load_failure(path: &Path, error: &SliceError, report: &Path, ext: &str) -> CliFailure {
    #[cfg(not(target_os = "linux"))]
    let _ = report;
    let detail = if ext == "stl" {
        "Loading of a model file failed.".to_owned()
    } else {
        match error {
            SliceError::ModelRead(inner) => model_detail(inner, ext),
            SliceError::EmptyInput => {
                "The supplied file couldn't be read because it's empty.".to_owned()
            }
            SliceError::InvalidInput(message) if matches!(ext, "obj" | "amf" | "drc") => {
                message.clone()
            }
            _ => "Loading of a model file failed.".to_owned(),
        }
    };
    CliFailure::invalid_model_input(
        path,
        #[cfg(target_os = "linux")]
        report,
    )
    .with_stderr(format!("{}: {detail}\n", path.display()))
}

fn model_detail(error: &SliceError, ext: &str) -> String {
    match error {
        SliceError::EmptyInput if ext != "stl" => {
            "The supplied file couldn't be read because it's empty.".to_owned()
        }
        SliceError::InvalidInput(message) if matches!(ext, "obj" | "amf" | "drc") => {
            message.clone()
        }
        _ => "Loading of a model file failed.".to_owned(),
    }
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
