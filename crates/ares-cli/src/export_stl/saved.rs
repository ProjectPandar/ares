use std::{path::Path, sync::Arc};

use ares_core::{CliModel, CliPresetProject, LoadSettingsRequest, SavedStlExportOptions};

use super::validate::ExportRequest;
use crate::{
    CliFailure,
    failure::slice_error_to_failure,
    first_3mf::{Admission, load_input_model},
    preset_sources::{ExportPresets, as_load_settings_files},
};

/// Export the objects of a saved first project, merged with the models of any later
/// inputs (`OrcaSlicer.cpp:4040-4056,8332-8370`).
pub(super) fn export(
    (args, loaded): (&ExportRequest<'_>, Option<&ExportPresets>),
    files: &[(Arc<Vec<u8>>, &str)],
    models: Vec<Option<CliModel>>,
    input_path: &str,
    (admission, report): (&mut Admission, &Path),
) -> Result<Result<Vec<ares_core::StlExport>, ares_core::SliceError>, CliFailure> {
    let failed = |error| {
        slice_error_to_failure(
            error,
            report,
            #[cfg(target_os = "linux")]
            0,
        )
    };
    let input = &files[0].0;
    let followed = files.len() > 1;
    let options = SavedStlExportOptions {
        convert_unit: args.convert_unit,
        repair: args.repair,
        orient: args.orient,
        // OrcaSlicer.cpp:1545,1768: only a run that ends with the BBL 3MF starts unarranged.
        arrange: args.arrange.forced()
            || (!args.arrange.disabled()
                && (followed || !ares_core::saved_project_is_bbl_family(input))),
        allow_rotations: args.arrange_options.0,
        allow_multicolor_oneplate: args.allow_multicolor_oneplate,
    };
    let (settings, filaments) = loaded.map_or_else(Default::default, |loaded| {
        (
            as_load_settings_files(&loaded.settings),
            as_load_settings_files(&loaded.filaments),
        )
    });
    let request = match loaded {
        Some(loaded) => loaded.request(&settings, &filaments, &args.overrides),
        None => LoadSettingsRequest {
            settings: &[],
            filaments: &[],
            loaded_sources: None,
            overrides: &args.overrides,
        },
    };
    let project = if followed {
        let mut project = match admission.take() {
            Some(project) => project,
            None => CliPresetProject::open_3mf(Arc::clone(input), true).map_err(failed)?,
        };
        project.followed_by_input();
        project
    } else if loaded.is_some() {
        return Ok(ares_core::export_saved_stl_project(
            input,
            Some(&request),
            input_path,
            options,
        ));
    } else if let Some(project) = admission.take() {
        project
    } else {
        return Ok(ares_core::export_saved_stl_project(
            input, None, input_path, options,
        ));
    };
    let catalog = if loaded.is_none() {
        let source = project.upward_source().map_err(failed)?;
        let resources = crate::installed_resources::resolve(None)?;
        Some(crate::project_presets::load_system_catalog(
            &resources,
            args.datadir,
            source,
        )?)
    } else {
        None
    };
    let project = match project.into_refreshed_project(&request, None, catalog.as_ref()) {
        Ok(project) => project,
        Err(error) if loaded.is_some() => return Ok(Err(error)),
        Err(error) => return Err(failed(error)),
    };
    let mut later = Vec::with_capacity(files.len() - 1);
    for ((path, (bytes, _)), model) in args.inputs.iter().zip(files).zip(models).skip(1) {
        later.push(match model {
            Some(model) => model,
            None => {
                load_input_model((path, bytes), (false, None), report, None)?.ok_or_else(|| {
                    CliFailure::invalid_model_input(
                        path,
                        #[cfg(target_os = "linux")]
                        report,
                    )
                })?
            }
        });
    }
    Ok(ares_core::export_saved_stl_project_from_project(
        project, later, input_path, options,
    ))
}
