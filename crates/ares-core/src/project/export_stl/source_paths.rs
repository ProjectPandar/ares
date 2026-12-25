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
    export_models(inputs, &source_paths, ExportFlags { repair, orient }, None)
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
            arrange,
            orient: options.orient,
            arrange_options: (options.allow_rotations, options.align_to_y_axis),
            repair: options.repair,
            transforms: &[],
        },
        (&[], &[]),
    )
}

/// Export CLI STL inputs with clone counts and filament slots applied before arrangement.
pub fn export_stls_arranged_cli_with_source_paths<'a>(
    inputs: impl IntoIterator<Item = (&'a [u8], &'a str, &'a str)>,
    presets: LoadSettingsRequest<'a>,
    options: StlArrangeOptions,
    (arrange, clones, filament_ids): (crate::CliArrangeMode, &[i32], &[i32]),
    transforms: &'a [crate::CliSavedProjectTransform],
) -> Result<Vec<StlExport>, SliceError> {
    let (inputs, source_paths) = split_paths(inputs);
    arranged::export_stls_arranged_inner(
        inputs,
        &source_paths,
        presets,
        ArrangedExportOptions {
            arrange,
            orient: options.orient,
            arrange_options: (options.allow_rotations, options.align_to_y_axis),
            repair: options.repair,
            transforms,
        },
        (clones, filament_ids),
    )
}
