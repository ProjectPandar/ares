use std::{
    path::{Path, PathBuf},
    sync::Arc,
};

use ares_core::{CliModel, ImportedStl, SliceError};

use crate::CliFailure;

#[path = "take.rs"]
mod take;
pub(super) use take::take_first_model;

/// One positional input loaded once by admission.
pub(crate) struct LoadedInput {
    pub(crate) path: PathBuf,
    pub(crate) filename: String,
    pub(crate) bytes: Arc<Vec<u8>>,
    pub(crate) model: Option<CliModel>,
}

impl LoadedInput {
    pub(super) fn into_model(self, report: &Path) -> Result<CliModel, CliFailure> {
        Ok(match self.model {
            Some(model) => model,
            None => load_input_model((&self.path, &self.bytes), (false, None), report, None)?
                .ok_or_else(|| {
                    let ext = crate::input_extension(&self.path).unwrap_or_default();
                    match crate::unsupported_model_format(&ext) {
                        Some(error) => CliFailure::Legacy(Box::new(error)),
                        None => CliFailure::invalid_model_input(
                            &self.path,
                            #[cfg(target_os = "linux")]
                            report,
                        ),
                    }
                })?,
        })
    }
}

pub(super) fn refuse_unknown_format(
    path: &Path,
    slicing: bool,
    report: &Path,
) -> Result<(), CliFailure> {
    #[cfg(not(target_os = "linux"))]
    let _ = report;
    let ext = crate::input_extension(path).unwrap_or_default();
    // The route itself slices STEP and names the formats Native reads but Ares does not.
    if crate::unsupported_model_format(&ext).is_some() || (slicing && crate::is_cad_extension(&ext))
    {
        return Ok(());
    }
    Err(CliFailure::invalid_model_input(
        path,
        #[cfg(target_os = "linux")]
        report,
    )
    .with_stderr(format!(
        "{}: Unknown file format: input file must have .stl, .obj, or .amf(.xml) extension.\n",
        path.display()
    )))
}

pub(super) fn read_input(path: &Path, report: &Path) -> Result<Vec<u8>, CliFailure> {
    #[cfg(not(target_os = "linux"))]
    let _ = report;
    std::fs::read(path).map_err(|error| {
        if error.kind() == std::io::ErrorKind::NotFound {
            CliFailure::missing_input(
                path,
                #[cfg(target_os = "linux")]
                report,
            )
        } else {
            CliFailure::invalid_model_input(
                path,
                #[cfg(target_os = "linux")]
                report,
            )
        }
    })
}

pub(super) fn input_name(path: &Path) -> String {
    path.file_name()
        .map_or_else(|| "input".to_owned(), crate::inspect_load::source_string)
}

pub(crate) fn load_input_model(
    (path, bytes): (&Path, &[u8]),
    (first, selection): (bool, Option<u32>),
    report: &Path,
    mut diagnostics: Option<&mut crate::diagnostics::DiagnosticLog>,
) -> Result<Option<CliModel>, CliFailure> {
    let ext = crate::input_extension(path).unwrap_or_default();
    let filename = input_name(path);
    let filename = filename.as_str();
    if ext == "amf" {
        return match CliModel::amf_with_diagnostic(bytes, filename) {
            Ok((model, _)) => Ok(Some(model)),
            Err(error) => {
                if let Some(diagnostics) = diagnostics {
                    diagnostics.amf_load_error(&error);
                }
                Err(CliFailure::invalid_model_input(
                    path,
                    #[cfg(target_os = "linux")]
                    report,
                )
                .with_stderr(format!("{}: {error}\n", path.display())))
            }
        };
    }
    let model = match ext.as_str() {
        "3mf" => CliModel::plain_3mf_selected(bytes, filename, first, selection),
        "stl" | "oltp" => {
            ImportedStl::read(bytes, filename).map(|model| CliModel::Stl(Box::new(model)))
        }
        "obj" => {
            let log = std::cell::RefCell::new(diagnostics.as_deref_mut());
            CliModel::obj_with_mtl(bytes, filename, |_, mtl| {
                match log.borrow_mut().as_deref_mut() {
                    Some(log) => crate::preset_sources::resolve_obj_mtl_logged(path, mtl, log),
                    None => crate::preset_sources::resolve_obj_mtl(path, mtl),
                }
            })
        }
        "drc" => CliModel::drc(bytes, filename),
        _ => return Ok(None),
    };
    match model {
        Ok(model) => {
            if let CliModel::Obj(volume, _) = &model
                && volume.convex_hull_failed()
                && let Some(diagnostics) = diagnostics.as_deref_mut()
            {
                diagnostics.convex_hull_failed();
            }
            Ok(Some(model))
        }
        Err(SliceError::FileListInvalidOrder) => Err(CliFailure::invalid_file_list_order(report)),
        Err(error @ SliceError::EmptySelectedPlate) => {
            Err(CliFailure::empty_selected_import(path, report, error))
        }
        Err(error) => {
            if ext == "obj"
                && let Some(diagnostics) = diagnostics
            {
                diagnostics.obj_load_error(path, &error);
            }
            Err(model_load_failure(path, &error, report, &ext))
        }
    }
}

fn model_load_failure(path: &Path, error: &SliceError, report: &Path, ext: &str) -> CliFailure {
    #[cfg(not(target_os = "linux"))]
    let _ = report;
    let detail = if matches!(ext, "stl" | "oltp") {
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

pub(super) fn open_3mf_failure(
    error: SliceError,
    (first, path, filename): (&Path, &Path, &str),
    (bytes, legacy_model_read): (&[u8], bool),
) -> CliFailure {
    if let Some(detail) = CliFailure::model_import_detail(&error) {
        return CliFailure::invalid_model_input_detail(
            first,
            #[cfg(target_os = "linux")]
            path,
            detail.to_owned(),
        );
    }
    match error {
        SliceError::ModelRead(inner) if !legacy_model_read => {
            if !bytes.is_empty() && matches!(inner.as_ref(), SliceError::EmptyInput) {
                CliFailure::invalid_model_input_detail(
                    first,
                    #[cfg(target_os = "linux")]
                    path,
                    "The supplied file couldn't be read because it's empty.".to_owned(),
                )
            } else {
                CliFailure::invalid_model_input(
                    first,
                    #[cfg(target_os = "linux")]
                    path,
                )
            }
        }
        SliceError::EmbeddedPresetIni(detail) => CliFailure::invalid_model_input_detail(
            first,
            #[cfg(target_os = "linux")]
            path,
            detail,
        ),
        SliceError::FileVersionNotSupported
            if ares_core::saved_project_is_empty(bytes, filename) =>
        {
            CliFailure::empty_selected_import(first, path, SliceError::EmptySelectedPlate)
        }
        error => crate::failure::slice_error_to_failure(
            error,
            path,
            #[cfg(target_os = "linux")]
            0,
        ),
    }
}

pub(super) fn is_unopenable_3mf(error: &SliceError) -> bool {
    let SliceError::ModelRead(inner) = error else {
        return false;
    };
    matches!(inner.as_ref(), SliceError::EmptyInput)
        || matches!(
            inner.as_ref(),
            SliceError::InvalidInput(message)
                if message.starts_with("invalid project archive:")
                    && !message.starts_with("invalid project archive: entry ")
        )
}

pub(super) fn log_loaded_diagnostics(
    diagnostics: &mut crate::diagnostics::DiagnosticLog,
    loaded: &ares_core::Project,
) {
    if let Some(reason) = loaded.embedded_settings_parse_error() {
        diagnostics.embedded_settings_parse_error(reason);
    }
    for error in loaded.loader_errors() {
        diagnostics.error(format_args!("{error}"));
    }
    for _ in 0..loaded.failed_convex_hull_count() {
        diagnostics.convex_hull_failed();
    }
}

pub(super) fn report_failure(
    failure: CliFailure,
    report: Option<&Path>,
) -> Result<super::Admission, CliFailure> {
    match report {
        Some(_) => Err(failure),
        None => failure.report_without_result(),
    }
}

pub(super) fn reject_later_amf_inches(
    index: usize,
    model: Option<&CliModel>,
    report: &Path,
) -> Result<(), CliFailure> {
    if index > 0
        && model.is_some_and(|model| {
            matches!(
                model,
                CliModel::Amf {
                    use_inches: true,
                    ..
                }
            )
        })
    {
        return Err(CliFailure::invalid_file_list_order(report));
    }
    Ok(())
}
