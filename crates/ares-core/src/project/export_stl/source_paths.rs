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
    orient: bool,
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
    orient: bool,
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

/// Export STL and plain 3MF inputs with the default arranged placement
/// applied, in arranged model order. Preset composition and bed inputs
/// come from the loaded presets exactly as on the direct slice route.
/// Anything else stays on the caller's raw route.
pub fn export_stls_arranged<'a>(
    inputs: impl IntoIterator<Item = (&'a [u8], &'a str)>,
    presets: LoadSettingsRequest<'a>,
    arrange: crate::CliArrangeMode,
    options: StlArrangeOptions,
) -> Result<Vec<StlExport>, SliceError> {
    arranged::export_stls_arranged_inner(
        inputs,
        &[],
        presets,
        ArrangedExportOptions {
            convert_unit: false,
            arrange,
            orient: options.orient,
            arrange_options: (options.allow_rotations, options.align_to_y_axis),
            repair: options.repair,
        },
    )
}

/// Export STL, plain 3MF, OBJ, and AMF inputs with the default arranged
/// placement applied, using each input's resolved source path.
pub fn export_stls_arranged_with_source_paths<'a>(
    inputs: impl IntoIterator<Item = (&'a [u8], &'a str, &'a str)>,
    presets: LoadSettingsRequest<'a>,
    arrange: crate::CliArrangeMode,
    options: StlArrangeOptions,
) -> Result<Vec<StlExport>, SliceError> {
    let (inputs, source_paths) = split_paths(inputs);
    arranged::export_stls_arranged_inner(
        inputs,
        &source_paths,
        presets,
        ArrangedExportOptions {
            convert_unit: false,
            arrange,
            orient: options.orient,
            arrange_options: (options.allow_rotations, options.align_to_y_axis),
            repair: options.repair,
        },
    )
}

/// Export STL inputs with inferred unit conversion applied before the
/// default arrange, in arranged model order. The unit is decided once
/// over every input and applied to both loaders on the inputs that
/// infer to it. Preset composition and bed inputs come from the loaded
/// presets exactly as on the direct slice route.
pub fn export_stls_arranged_with_unit_conversion<'a>(
    inputs: impl IntoIterator<Item = (&'a [u8], &'a str)>,
    presets: LoadSettingsRequest<'a>,
    arrange: crate::CliArrangeMode,
    options: StlArrangeOptions,
) -> Result<Vec<StlExport>, SliceError> {
    arranged::export_stls_arranged_inner(
        inputs,
        &[],
        presets,
        ArrangedExportOptions {
            convert_unit: true,
            arrange,
            orient: options.orient,
            arrange_options: (options.allow_rotations, options.align_to_y_axis),
            repair: options.repair,
        },
    )
}

/// Export STL, plain 3MF, OBJ, and AMF inputs with inferred unit conversion
/// and the default arranged placement, using each input's resolved path.
pub fn export_stls_arranged_with_unit_conversion_and_source_paths<'a>(
    inputs: impl IntoIterator<Item = (&'a [u8], &'a str, &'a str)>,
    presets: LoadSettingsRequest<'a>,
    arrange: crate::CliArrangeMode,
    options: StlArrangeOptions,
) -> Result<Vec<StlExport>, SliceError> {
    let (inputs, source_paths) = split_paths(inputs);
    arranged::export_stls_arranged_inner(
        inputs,
        &source_paths,
        presets,
        ArrangedExportOptions {
            convert_unit: true,
            arrange,
            orient: options.orient,
            arrange_options: (options.allow_rotations, options.align_to_y_axis),
            repair: options.repair,
        },
    )
}
