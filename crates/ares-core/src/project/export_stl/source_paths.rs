use crate::{LoadSettingsRequest, SliceError};

use super::arranged::{self, ArrangedExportOptions};
use super::{ExportFlags, StlArrangeOptions, StlExport, export_models};

fn split_paths<'a>(
    inputs: impl IntoIterator<Item = (&'a [u8], &'a str, &'a str)>,
) -> (Vec<(&'a [u8], &'a str)>, Vec<String>) {
    inputs
        .into_iter()
        .map(|(input, filename, source_path)| ((input, filename), source_path.to_owned()))
        .unzip()
}

/// Export STL, plain 3MF, OBJ, and AMF inputs raw, using each input's
/// resolved source path for empty-name fallback filenames.
pub fn export_stls_with_source_paths<'a>(
    inputs: impl IntoIterator<Item = (&'a [u8], &'a str, &'a str)>,
    repair: bool,
    orient: Option<crate::OrientationDiagnostic<'_>>,
) -> Result<Vec<StlExport>, SliceError> {
    let (inputs, source_paths) = split_paths(inputs);
    export_models(
        inputs,
        &source_paths,
        ExportFlags {
            repair,
            convert_unit: false,
            orient,
        },
        None,
    )
}

/// Export STL, plain 3MF, OBJ, and AMF inputs with inferred unit conversion,
/// using each input's resolved source path for empty-name fallback filenames.
pub fn export_stls_with_unit_conversion_and_source_paths<'a>(
    inputs: impl IntoIterator<Item = (&'a [u8], &'a str, &'a str)>,
    repair: bool,
    orient: Option<crate::OrientationDiagnostic<'_>>,
) -> Result<Vec<StlExport>, SliceError> {
    let (inputs, source_paths) = split_paths(inputs);
    export_models(
        inputs,
        &source_paths,
        ExportFlags {
            repair,
            convert_unit: true,
            orient,
        },
        None,
    )
}

/// Export STL, plain 3MF, OBJ, and AMF inputs with the default arranged
/// placement applied, using each input's resolved source path.
pub fn export_stls_arranged_with_source_paths<'a>(
    inputs: impl IntoIterator<Item = (&'a [u8], &'a str, &'a str)>,
    presets: LoadSettingsRequest<'a>,
    arrange: crate::CliArrangeMode,
    options: StlArrangeOptions<'_>,
) -> Result<Vec<StlExport>, SliceError> {
    let (inputs, source_paths) = split_paths(inputs);
    arranged::export_stls_arranged_inner(
        inputs
            .into_iter()
            .map(|(bytes, filename)| arranged::ArrangedInput::Bytes { bytes, filename }),
        &source_paths,
        presets,
        ArrangedExportOptions {
            convert_unit: false,
            arrange,
            orient: options.orient,
            arrange_options: (options.allow_rotations, options.align_to_y_axis),
            repair: options.repair,
        },
        (&[], &[]),
    )
}

/// Export CLI STL inputs with clone counts and filament slots applied before arrangement.
pub fn export_stls_arranged_cli_with_source_paths<'a>(
    inputs: impl IntoIterator<Item = (&'a [u8], &'a str, &'a str)>,
    presets: LoadSettingsRequest<'a>,
    options: StlArrangeOptions,
    (arrange, convert_unit, clones, filament_ids): (crate::CliArrangeMode, bool, &[i32], &[i32]),
) -> Result<Vec<StlExport>, SliceError> {
    let (inputs, source_paths) = split_paths(inputs);
    arranged::export_stls_arranged_inner(
        inputs
            .into_iter()
            .map(|(bytes, filename)| arranged::ArrangedInput::Bytes { bytes, filename }),
        &source_paths,
        presets,
        ArrangedExportOptions {
            convert_unit,
            arrange,
            orient: options.orient,
            arrange_options: (options.allow_rotations, options.align_to_y_axis),
            repair: options.repair,
        },
        (clones, filament_ids),
    )
}

/// Export STL, plain 3MF, OBJ, and AMF inputs with inferred unit conversion
/// and the default arranged placement, using each input's resolved path.
pub fn export_stls_arranged_with_unit_conversion_and_source_paths<'a>(
    inputs: impl IntoIterator<Item = (&'a [u8], &'a str, &'a str)>,
    presets: LoadSettingsRequest<'a>,
    arrange: crate::CliArrangeMode,
    options: StlArrangeOptions<'_>,
) -> Result<Vec<StlExport>, SliceError> {
    let (inputs, source_paths) = split_paths(inputs);
    arranged::export_stls_arranged_inner(
        inputs
            .into_iter()
            .map(|(bytes, filename)| arranged::ArrangedInput::Bytes { bytes, filename }),
        &source_paths,
        presets,
        ArrangedExportOptions {
            convert_unit: true,
            arrange,
            orient: options.orient,
            arrange_options: (options.allow_rotations, options.align_to_y_axis),
            repair: options.repair,
        },
        (&[], &[]),
    )
}

/// Arranged export of every STL already parsed by CLI admission.
pub fn export_stls_arranged_from_imported(
    inputs: impl IntoIterator<Item = (crate::ImportedStl, String)>,
    input_paths: &[String],
    presets: LoadSettingsRequest<'_>,
    (arrange, options, convert_unit): (crate::CliArrangeMode, StlArrangeOptions, bool),
) -> Result<Vec<StlExport>, SliceError> {
    arranged::export_stls_arranged_inner(
        inputs
            .into_iter()
            .map(|(model, filename)| arranged::ArrangedInput::Loaded {
                model: Box::new(model),
                filename,
            }),
        input_paths,
        presets,
        ArrangedExportOptions {
            convert_unit,
            arrange,
            orient: options.orient,
            arrange_options: (options.allow_rotations, options.align_to_y_axis),
            repair: options.repair,
        },
        (&[], &[]),
    )
}
