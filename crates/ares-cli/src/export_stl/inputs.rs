use std::{
    fs,
    path::{Path, PathBuf},
    sync::Arc,
};

use ares_core::ImportedStl;

use super::validate::stl_failure;
use crate::{
    CliFailure,
    failure::StlExportFailure,
    first_3mf::{Admission, LoadedInput},
};

pub(super) struct ReadInputs<'a> {
    pub(super) files: Vec<(Arc<Vec<u8>>, &'a str)>,
    pub(super) stl_models: Vec<Option<ImportedStl>>,
}

/// Move the positional inputs already admitted once out of `Admission`, with
/// each loaded STL model kept beside its bytes for arranged export.
pub(super) fn take_inputs<'a>(
    inputs: &'a [PathBuf],
    report_path: &Path,
    allow_newer_file: bool,
    admission: &mut Admission,
) -> Result<ReadInputs<'a>, CliFailure> {
    let loaded = admission.take_inputs();
    if loaded.len() == inputs.len() && !loaded.is_empty() {
        let mut loaded = loaded.into_iter();
        let mut files = Vec::with_capacity(inputs.len());
        let mut stl_models = Vec::with_capacity(inputs.len());
        for path in inputs {
            let LoadedInput { bytes, model, .. } = loaded.next().expect("admission length checked");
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
            let stl = match model {
                Some(ares_core::CliModel::Stl(stl)) => Some(*stl),
                _ => None,
            };
            stl_models.push(stl);
            files.push((bytes, filename));
        }
        return Ok(ReadInputs { files, stl_models });
    }
    let files: Vec<(Arc<Vec<u8>>, &'a str)> =
        read_inputs(inputs, report_path, allow_newer_file, admission.is_open())?
            .into_iter()
            .map(|(bytes, filename)| (Arc::new(bytes), filename))
            .collect();
    let count = files.len();
    Ok(ReadInputs {
        files,
        stl_models: vec![None; count],
    })
}

/// Fallback for routes whose admission only opened the first 3MF (the
/// `slice --export-stl` subcommand); direct routes move the admitted inputs.
fn read_inputs<'a>(
    inputs: &'a [PathBuf],
    report_path: &Path,
    allow_newer_file: bool,
    first_admitted: bool,
) -> Result<Vec<(Vec<u8>, &'a str)>, CliFailure> {
    let failure = |kind, detail| stl_failure(report_path, kind, detail);
    let any_later_3mf = inputs.iter().skip(1).any(|path| {
        path.extension()
            .is_some_and(|ext| ext.eq_ignore_ascii_case("3mf"))
    });
    let mut files = Vec::with_capacity(inputs.len());
    for (index, path) in inputs.iter().enumerate() {
        let bytes = fs::read(path).map_err(|err| match err.kind() {
            std::io::ErrorKind::NotFound => CliFailure::missing_input(
                path,
                #[cfg(target_os = "linux")]
                report_path,
            ),
            _ => failure(StlExportFailure::Input, err.to_string()),
        })?;
        let filename = path
            .file_name()
            .and_then(|name| name.to_str())
            .ok_or_else(|| {
                failure(
                    StlExportFailure::Unsupported,
                    "invalid source filename".to_owned(),
                )
            })?;
        let is_3mf = Path::new(filename)
            .extension()
            .is_some_and(|ext| ext.eq_ignore_ascii_case("3mf"));
        if inputs.len() > 1
            && index == 0
            && (is_3mf || any_later_3mf)
            && !(is_3mf && first_admitted)
        {
            crate::project_checks::admit_leading_input(
                &bytes,
                filename,
                path,
                (allow_newer_file, false),
                (report_path, report_path, inputs),
            )?;
        } else if inputs.len() > 1
            && index > 0
            && is_3mf
            && ares_core::is_bbl_family_3mf_input(&bytes)
        {
            return Err(CliFailure::invalid_file_list_order(report_path));
        }
        files.push((bytes, filename));
    }
    Ok(files)
}

pub(super) fn export_loaded_stls(
    stl_models: Vec<Option<ImportedStl>>,
    files: &[(Arc<Vec<u8>>, &str)],
    source_paths: &[String],
    presets: ares_core::LoadSettingsRequest<'_>,
    (arrange, convert_unit, orient, repair, arrange_options): (
        ares_core::CliArrangeMode,
        bool,
        bool,
        bool,
        (bool, Option<bool>),
    ),
) -> Result<Vec<ares_core::StlExport>, ares_core::SliceError> {
    let models = stl_models
        .into_iter()
        .zip(files.iter())
        .map(|(model, (_, filename))| (model.expect("checked above"), (*filename).to_owned()))
        .collect::<Vec<_>>();
    ares_core::export_stls_arranged_from_imported(
        models,
        source_paths,
        presets,
        (
            arrange,
            ares_core::StlArrangeOptions {
                orient,
                repair,
                allow_rotations: arrange_options.0,
                align_to_y_axis: arrange_options.1,
            },
            convert_unit,
        ),
    )
}
