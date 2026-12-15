use std::{fs, io, io::Write, path::Path};

use ares_core::{CliPresetProject, ConfigOverrides, SliceError};

use crate::{
    args::DirectSliceArgs,
    failure::{CliFailure, slice_error_to_failure},
    preset_sources::{ExportPresets, as_load_settings_files},
};

pub(super) fn run(
    input: &Path,
    destination: &Path,
    args: &mut DirectSliceArgs,
    overrides: &ConfigOverrides,
    warnings: &mut crate::PositionalWarnings,
) -> Result<(), CliFailure> {
    let report = args
        .outputdir
        .as_deref()
        .unwrap_or_else(|| Path::new("."))
        .join("result.json");
    let project = fs::read(input)?;
    let opened = CliPresetProject::open_3mf(&project, args.allow_newer_file).map_err(|error| {
        if matches!(
            error,
            SliceError::FileVersionNotSupported | SliceError::ModelRead(_)
        ) {
            CliFailure::positional_project_load_error(
                error,
                input,
                &report,
                #[cfg(target_os = "linux")]
                0,
            )
        } else {
            io::Error::other(error).into()
        }
    })?;
    let explicit = args.load_settings.is_some() || args.load_filaments.is_some();
    let context = args
        .project_actions
        .context(ares_core::SlicerContext::new(0));
    let post_process = opened
        .check_post_process(&context)
        .map_err(io::Error::other);
    if post_process.is_ok() {
        warnings.record(input, &report, opened.substitutions());
    }
    if explicit {
        post_process?;
    }
    let json = if explicit && opened.is_bbl_family_3mf() {
        export_explicit(opened, args, overrides, &report)?
    } else {
        let resources = crate::installed_resources::resolve(None)?;
        let catalog = crate::project_presets::load_resources_catalog(&resources)?;
        args.diagnostics.project_vendors(
            opened.upward_source().ok().flatten(),
            (&[], &[]),
            (None, Some(&catalog)),
            Some(&resources),
        );
        opened
            .export_settings_with_catalog(&catalog, overrides)
            .map_err(io::Error::other)?
    };
    write(destination, &json)?;
    #[cfg(target_os = "linux")]
    crate::result_json::write_action_result(
        &report,
        (0, "Success."),
        (0, args.strict),
        &[],
        &warnings.take(),
    );
    Ok(())
}

fn export_explicit(
    project: CliPresetProject<'_>,
    args: &DirectSliceArgs,
    overrides: &ConfigOverrides,
    report: &Path,
) -> Result<Vec<u8>, CliFailure> {
    let files = ExportPresets::read(args, report)?;
    let settings = as_load_settings_files(&files.settings);
    let filaments = as_load_settings_files(&files.filaments);
    project
        .export_settings_with_load_settings(
            &files.request(&settings, &filaments),
            args.enable_timelapse,
            overrides,
        )
        .map_err(|error| match error {
            SliceError::PresetAdmission(_) | SliceError::ProcessNotCompatible => {
                slice_error_to_failure(
                    error,
                    report,
                    #[cfg(target_os = "linux")]
                    0,
                )
            }
            other => io::Error::other(other).into(),
        })
}

pub(super) fn write(destination: &Path, json: &[u8]) -> Result<(), CliFailure> {
    if destination == Path::new("-") {
        io::stdout().lock().write_all(json)?;
    } else {
        // ConfigBase::save_to_json serializes before replacing the destination.
        let parent = destination
            .parent()
            .filter(|parent| !parent.as_os_str().is_empty())
            .unwrap_or_else(|| Path::new("."));
        let mut file = tempfile::NamedTempFile::new_in(parent)?;
        file.write_all(json)?;
        file.persist(destination).map_err(|error| error.error)?;
    }
    Ok(())
}
