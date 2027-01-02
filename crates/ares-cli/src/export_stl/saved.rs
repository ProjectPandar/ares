use std::{path::Path, sync::Arc};

use ares_core::{
    CliModel, CliPresetProject, LoadSettingsRequest, SavedStlExportOptions, SliceError,
};

use super::validate::ExportRequest;
use crate::{
    CliFailure,
    failure::{mixed_filament_load_failure, slice_error_to_failure},
    first_3mf::{Admission, load_input_model},
    native_refresh,
    preset_sources::{ExportPresets, as_load_settings_files},
};

/// Export the objects of a saved first project, merged with the models of any later
/// inputs (`OrcaSlicer.cpp:4040-4056,8332-8370`).
pub(super) fn export(
    (args, loaded): (&mut ExportRequest<'_>, Option<&ExportPresets>),
    files: &[(Arc<Vec<u8>>, &str)],
    models: Vec<Option<CliModel>>,
    input_path: &str,
    (admission, report, downward_machines, saved_events): (
        &mut Admission,
        &Path,
        &mut Vec<String>,
        &mut Vec<ares_core::SavedProjectDiagnostic>,
    ),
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
    let skip_objects = args.skip_objects.clone();
    let mut options = SavedStlExportOptions {
        orient: args.orient,
        // OrcaSlicer.cpp:1545,1768: only a run that ends with the BBL 3MF starts unarranged.
        arrange: args.arrange.forced()
            || (!args.arrange.disabled()
                && (followed || !ares_core::saved_project_is_bbl_family(input))),
        allow_rotations: args.arrange_options.0,
        allow_multicolor_oneplate: args.allow_multicolor_oneplate,
        align_to_y_axis: args.arrange_options.1,
        enable_timelapse: args.enable_timelapse,
        ensure_on_bed: args.ensure_on_bed,
        plate: None,
        repetitions: u32::try_from(args.repetitions.max(1)).unwrap_or(1),
        skip_objects: &skip_objects,
        arrange_forced: args.arrange.forced(),
    };
    let (settings, filaments) = loaded.map_or_else(Default::default, |loaded| {
        (
            as_load_settings_files(&loaded.settings),
            as_load_settings_files(&loaded.filaments),
        )
    });
    let mut project = match admission.take() {
        Some(project) => project,
        None => CliPresetProject::open_3mf(Arc::clone(input), true, files[0].1).map_err(failed)?,
    };
    if let Some(selection) = args.selection.filter(|_| !followed) {
        let plate = match project.validate_plate_selection(selection) {
            Ok(plate) => plate,
            Err(error) => {
                if let SliceError::InvalidPlateSelection { selection, total } = &error {
                    args.diagnostics.invalid_plate_selection(*selection, *total);
                }
                let upward =
                    crate::compatible_machine::project_upward(&project, None).unwrap_or_default();
                return Err(failed(error).with_upward_report(upward));
            }
        };
        if plate > 0 && project.is_bbl_family_3mf() {
            options.plate = Some(plate);
            project.prepare_import_scope(plate);
        }
    }
    if followed {
        project.followed_by_input();
    }
    let refresh = if project.is_cli_bbl_3mf() {
        load_refresh(args, &mut project, loaded, (&settings, &filaments), report)?
    } else {
        None
    };
    let request = match loaded {
        Some(loaded) => loaded.request(&settings, &filaments, &args.overrides),
        None => LoadSettingsRequest {
            settings: &[],
            filaments: &[],
            loaded_sources: None,
            overrides: &args.overrides,
        },
    };
    let identity = project.saved_printer_identity();
    let actions = args.actions;
    let upward = crate::compatible_machine::project_upward(&project, refresh.as_ref())?;
    let catalog = if loaded.is_none() && refresh.is_none() {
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
    args.diagnostics.project_vendors(
        project.upward_source().ok().flatten(),
        (
            &settings,
            &filaments,
            loaded.map(|presets| &presets.sources),
        ),
        (refresh.as_ref(), catalog.as_ref(), args.uptodate),
        None,
    );
    let mut project = match project.into_refreshed_project(
        &request,
        refresh.as_ref(),
        catalog.as_ref(),
        (args.uptodate, args.enable_timelapse),
    ) {
        Ok(project) => project,
        Err(error @ SliceError::MixedFilamentInvalid { .. }) => {
            args.diagnostics.project_slice_error(None, 0, &error);
            return Err(mixed_filament_load_failure(error, report, upward));
        }
        Err(error @ SliceError::MachineSwitchDefaultProcess { .. }) => {
            return Err(failed(error).with_upward_report(upward));
        }
        Err(error @ SliceError::InvalidValuesInProject(_)) => {
            return Err(failed(error).with_upward_report(upward));
        }
        Err(error) if loaded.is_some() => return Ok(Err(error)),
        Err(error) => return Err(failed(error)),
    };
    saved_events.extend(project.take_saved_project_load_events());
    let bed_reduction = project.take_pending_bed_reduction();
    if let Some((old, new)) = bed_reduction {
        args.diagnostics.bed_reduction(old, new);
    }
    let (targets, downward_failure) =
        match crate::downward::load(actions, report, (identity.as_ref(), None), args.warnings) {
            Ok(targets) => (targets, None),
            Err(failure) => (Vec::new(), Some(failure)),
        };
    if let Some(failure) = downward_failure {
        return Err(failure.with_upward_report(upward));
    }
    *downward_machines = project.check_downward(0, &targets);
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
    let convert_only;
    let transforms = if args.transforms.is_empty() && args.convert_unit {
        convert_only = [ares_core::CliSavedProjectTransform::ConvertUnit];
        &convert_only[..]
    } else {
        &args.transforms[..]
    };
    let exported = ares_core::export_saved_stl_project_from_project(
        project, later, input_path, options, transforms,
    );
    if let Err(error) = &exported
        && matches!(
            error,
            SliceError::AssemblyArrangeFailed
                | SliceError::InvalidPlateSelection { .. }
                | SliceError::MissingProjectPlate(_)
                | SliceError::NoSuitableObjects(_)
                | SliceError::NoPrintableObjectsAfterSkip { .. }
                | SliceError::EmptyVolumeBeforeApply
                | SliceError::PartlyOutside(_)
                | SliceError::EmptyVolumeAfterUnrotatedArrange { .. }
                | SliceError::InvalidValuesInProject(_)
                | SliceError::RepetitionsOfAllPlates
                | SliceError::RepetitionsPlateOutOfRange { .. }
                | SliceError::InvalidScaleRatio(_)
                | SliceError::InvalidRotationAngle(_)
        )
    {
        if matches!(
            error,
            SliceError::RepetitionsOfAllPlates
                | SliceError::RepetitionsPlateOutOfRange { .. }
                | SliceError::InvalidScaleRatio(_)
                | SliceError::InvalidRotationAngle(_)
        ) {
            args.diagnostics.project_slice_error(None, 0, error);
        }
        return Err(failed(error.clone()).with_upward_report(upward));
    }
    Ok(exported)
}

fn load_refresh(
    args: &mut ExportRequest<'_>,
    project: &mut CliPresetProject,
    loaded: Option<&ExportPresets>,
    (settings, filaments): (
        &[ares_core::LoadSettingsFile<'_>],
        &[ares_core::LoadSettingsFile<'_>],
    ),
    report: &Path,
) -> Result<Option<ares_core::NativeRefreshPresets>, CliFailure> {
    #[cfg(not(target_os = "linux"))]
    let _ = report;
    if let Some(loaded) = loaded {
        let refresh_settings = args
            .uptodate
            .then_some(args.uptodate_settings.unwrap_or_default());
        let (refresh, _) = native_refresh::load_for_replacement(
            native_refresh::RefreshInputs {
                datadir: args.datadir,
                resources_dir: None,
                settings: refresh_settings,
                filaments: None,
                #[cfg(target_os = "linux")]
                output: report,
            },
            project,
            (settings, filaments, &loaded.sources),
            Some(&mut *args.diagnostics),
        )?;
        return Ok(refresh);
    }
    if !args.uptodate && !args.skip_modified_gcodes {
        return Ok(None);
    }
    let Some(source) = project.upward_source().map_err(std::io::Error::other)? else {
        return Ok(None);
    };
    native_refresh::load_for_project(
        native_refresh::RefreshInputs {
            datadir: args.datadir,
            resources_dir: None,
            settings: args.uptodate_settings.filter(|_| args.uptodate),
            filaments: args.uptodate_filaments.filter(|_| args.uptodate),
            #[cfg(target_os = "linux")]
            output: report,
        },
        source,
        Some(&mut *args.diagnostics),
    )
    .map(Some)
}
