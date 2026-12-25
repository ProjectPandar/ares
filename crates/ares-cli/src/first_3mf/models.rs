use std::path::Path;

use ares_core::{CliModel, ImportedStl, SliceError};

use crate::CliFailure;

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
    path: &Path,
    bytes: &[u8],
    first: bool,
    selection: Option<u32>,
    report: &Path,
) -> Result<Option<CliModel>, CliFailure> {
    let ext = crate::input_extension(path).unwrap_or_default();
    let filename = input_name(path);
    let filename = filename.as_str();
    let model = match ext.as_str() {
        "3mf" => CliModel::plain_3mf_selected(bytes, filename, first, selection),
        "stl" | "oltp" => {
            ImportedStl::read(bytes, filename).map(|model| CliModel::Stl(Box::new(model)))
        }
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
        Err(error @ SliceError::EmptySelectedPlate) => {
            Err(CliFailure::empty_selected_import(path, report, error))
        }
        Err(error) => Err(model_load_failure(path, &error, report, &ext)),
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
