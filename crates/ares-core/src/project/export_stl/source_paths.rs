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
    export_models(inputs, &source_paths, ExportFlags { repair, orient }, None)
}

/// Export STL, plain 3MF, OBJ, and AMF inputs with inferred unit conversion,
/// using each input's resolved source path for empty-name fallback filenames.
pub fn export_stls_with_unit_conversion_and_source_paths<'a>(
    inputs: impl IntoIterator<Item = (&'a [u8], &'a str, &'a str)>,
    repair: bool,
    orient: Option<crate::OrientationDiagnostic<'_>>,
) -> Result<Vec<StlExport>, SliceError> {
    let inputs: Vec<_> = inputs.into_iter().collect();
    let (bytes, source_paths) = split_paths(inputs.clone());
    let ordered: Vec<_> = bytes
        .into_iter()
        .zip(source_paths.iter())
        .map(|((bytes, filename), path)| (bytes, filename, path.as_str()))
        .collect();
    let overrides = crate::ConfigOverrides::default();
    let presets = LoadSettingsRequest {
        loaded_sources: None,
        settings: &[],
        filaments: &[],
        overrides: &overrides,
    };
    let _ = inputs;
    export_stls_arranged_cli_with_source_paths(
        ordered,
        presets,
        StlArrangeOptions {
            orient,
            repair,
            allow_rotations: true,
            align_to_y_axis: None,
        },
        (crate::CliArrangeMode::Disable, &[], &[]),
        &[crate::CliSavedProjectTransform::ConvertUnit],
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
    options: StlArrangeOptions<'_>,
    (arrange, clones, filament_ids): (crate::CliArrangeMode, &[i32], &[i32]),
    transforms: &'a [crate::CliSavedProjectTransform],
) -> Result<Vec<StlExport>, SliceError> {
    let (inputs, source_paths) = split_paths(inputs);
    arranged::export_stls_arranged_inner(
        inputs
            .into_iter()
            .map(|(bytes, filename)| arranged::ArrangedInput::Bytes { bytes, filename }),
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
            arrange,
            orient: options.orient,
            arrange_options: (options.allow_rotations, options.align_to_y_axis),
            repair: options.repair,
            transforms: &[crate::CliSavedProjectTransform::ConvertUnit],
        },
        (&[], &[]),
    )
}

/// Arranged export of every STL already parsed by CLI admission.
pub fn export_stls_arranged_from_imported(
    inputs: impl IntoIterator<Item = (crate::ImportedStl, String)>,
    input_paths: &[String],
    presets: LoadSettingsRequest<'_>,
    (arrange, options, transforms): (
        crate::CliArrangeMode,
        StlArrangeOptions<'_>,
        &[crate::CliSavedProjectTransform],
    ),
    (clones, filament_ids): (&[i32], &[i32]),
) -> Result<Vec<StlExport>, SliceError> {
    arranged::export_stls_arranged_inner(
        inputs
            .into_iter()
            .enumerate()
            .map(|(index, (model, filename))| {
                let mut model = model;
                if let Some(slot) = filament_ids.get(index).copied().filter(|&id| id > 0) {
                    model = model.with_cli_filament_slot(Some(slot));
                }
                if let Some(count) = clones.get(index).copied().filter(|&count| count > 1) {
                    model = model.with_cli_clone_count(count as u16);
                }
                arranged::ArrangedInput::Loaded {
                    model: Box::new(model),
                    filename,
                }
            }),
        input_paths,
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
