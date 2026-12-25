use std::path::Path;

use ares_core::ImportedStl;

use crate::failure::CliFailure;

pub(super) fn import_stl(
    bytes: &[u8],
    name: &str,
    (path, output): (&Path, &Path),
    convert_unit: bool,
) -> Result<ImportedStl, CliFailure> {
    #[cfg(not(target_os = "linux"))]
    let _ = output;
    let mut model = ImportedStl::read(bytes, name).map_err(|_| {
        CliFailure::invalid_model_input(
            path,
            #[cfg(target_os = "linux")]
            output,
        )
    })?;
    if convert_unit && let Some(unit) = model.infer_unit() {
        model.convert_to_millimeters(unit);
    }
    Ok(model)
}

pub(super) fn convert_loaded_stl(mut stl: ImportedStl, convert_unit: bool) -> ImportedStl {
    if let (true, Some(unit)) = (convert_unit, stl.infer_unit()) {
        stl.convert_to_millimeters(unit);
    }
    stl
}

pub(super) fn load_amf(
    bytes: &[u8],
    name: &str,
    (path, output): (&Path, &Path),
    diagnostics: &mut crate::diagnostics::DiagnosticLog,
) -> Result<ares_core::CliModel, CliFailure> {
    #[cfg(not(target_os = "linux"))]
    let _ = output;
    let (model, _use_inches) =
        ares_core::CliModel::amf_with_diagnostic(bytes, name).map_err(|error| {
            diagnostics.amf_load_error(&error);
            CliFailure::invalid_model_input(
                path,
                #[cfg(target_os = "linux")]
                output,
            )
            .with_stderr(format!("{}: {error}\n", path.display()))
        })?;
    Ok(model)
}
