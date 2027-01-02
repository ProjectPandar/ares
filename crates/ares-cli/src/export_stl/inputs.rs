use std::{
    path::{Path, PathBuf},
    sync::Arc,
};

use ares_core::CliModel;

use super::validate::stl_failure;
use crate::{CliFailure, failure::StlExportFailure, first_3mf::Admission};

pub(super) struct ReadInputs<'a> {
    pub(super) files: Vec<(Arc<Vec<u8>>, &'a str)>,
    pub(super) models: Vec<Option<CliModel>>,
}

/// The admitted positional inputs, each loaded model beside its bytes for arranged export.
pub(super) fn take_inputs<'a>(
    inputs: &'a [PathBuf],
    report_path: &Path,
    admission: &mut Admission,
) -> Result<ReadInputs<'a>, CliFailure> {
    let mut files = Vec::with_capacity(inputs.len());
    let mut models = Vec::with_capacity(inputs.len());
    for (path, input) in inputs.iter().zip(admission.take_inputs()) {
        let filename = path
            .file_name()
            .and_then(|name| name.to_str())
            .ok_or_else(|| {
                stl_failure(
                    report_path,
                    StlExportFailure::Unsupported,
                    "invalid source filename".to_owned(),
                )
            })?;
        models.push(input.model);
        files.push((input.bytes, filename));
    }
    Ok(ReadInputs { files, models })
}

type LoadedStlInputs<'a> = (Vec<Option<CliModel>>, &'a [(Arc<Vec<u8>>, &'a str)]);

pub(super) fn export_loaded_stls(
    (models, files): LoadedStlInputs<'_>,
    source_paths: &[String],
    presets: ares_core::LoadSettingsRequest<'_>,
    (arrange, orient, arrange_options): (
        ares_core::CliArrangeMode,
        Option<ares_core::OrientationDiagnostic<'_>>,
        (bool, Option<bool>),
    ),
    ((clones, filament_ids), transforms): (
        (&[i32], &[i32]),
        &[ares_core::CliSavedProjectTransform],
    ),
) -> Result<
    (
        Vec<ares_core::StlExport>,
        Vec<ares_core::SavedProjectDiagnostic>,
    ),
    ares_core::SliceError,
> {
    let models = models
        .into_iter()
        .zip(files.iter())
        .map(|(model, (_, filename))| match model {
            Some(CliModel::Stl(stl)) => (*stl, (*filename).to_owned()),
            _ => unreachable!("checked above"),
        })
        .collect::<Vec<_>>();
    ares_core::export_stls_arranged_from_imported(
        models,
        source_paths,
        presets,
        (
            arrange,
            ares_core::StlArrangeOptions {
                orient,
                allow_rotations: arrange_options.0,
                align_to_y_axis: arrange_options.1,
            },
            transforms,
        ),
        (clones, filament_ids),
    )
}
