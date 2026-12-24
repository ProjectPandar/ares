use std::path::Path;

use crate::{
    args::DirectSliceArgs,
    failure::{
        CliFailure,
        plate::{is_plate_error, plate_failure},
    },
};
use ares_core::{
    CliPresetProject, LoadSettingsRequest, LoadSettingsSliceRequest, SliceError, SlicedPlate,
    SlicerContext,
};

pub(super) fn candidate(args: &DirectSliceArgs) -> bool {
    let [input] = args.inputs.as_slice() else {
        return false;
    };
    input
        .extension()
        .is_some_and(|ext| ext.eq_ignore_ascii_case("3mf"))
        && args.selection == Some(0)
        && matches!(args.orient, Some(0 | 1))
        && args
            .outputdir
            .as_ref()
            .is_some_and(|dir| !dir.as_os_str().is_empty())
        && matches!(args.load_settings.as_deref(), Some([m,p]) if !m.is_empty() && !p.is_empty())
        && matches!(args.load_filaments.as_deref(), Some([f]) if !f.is_empty())
        && !args.arrange.requested()
        && !args.min_save
        && !args.uptodate
}

pub(super) fn export(
    args: &mut DirectSliceArgs,
    (bytes, filename, preloaded): (Vec<u8>, &str, Option<CliPresetProject>),
    presets: LoadSettingsRequest<'_>,
    (overrides, plate): (&ares_core::ConfigOverrides, &mut SlicedPlate),
    report: &Path,
) -> Result<Result<Vec<u8>, SliceError>, CliFailure> {
    let mut project = match preloaded {
        Some(project) => project,
        None => match CliPresetProject::open(bytes, args.allow_newer_file) {
            Ok(project) => project,
            Err(error) => return Ok(Err(error)),
        },
    };
    if !project.is_plain_3mf() || ares_core::is_saved_project_input(project.input(), filename) {
        return Err(super::unsupported_option(report, "--slice"));
    }
    if args.repair == Some(true)
        && let Err(error) = project.repair_volumes()
    {
        return Ok(Err(error));
    }
    let Some(model) = project.project() else {
        return Err(super::unsupported_option(report, "--slice"));
    };
    let count = model.objects().len() as u32;
    if let Some(selection) = args.selection
        && selection < 0
    {
        args.diagnostics
            .invalid_plate_selection(selection, model.objects().len());
        return Ok(Err(SliceError::InvalidPlateSelection {
            selection,
            total: model.objects().len(),
        }));
    }
    let resources = crate::installed_resources::resolve(None)?;
    let catalog = crate::project_presets::sliced_export_catalog(&resources, None, None)?;
    let strict = args.strict_enabled();
    let context = SlicerContext::new(0)
        .with_no_check(args.no_check)
        .with_allow_mix_temp(args.allow_mix_temp)
        .with_cli_path_conflict_check()
        .with_cli_warning_admission(strict)
        .with_cli_arrange_mode(args.arrange.core_mode())
        .with_cli_arrange_rotations(args.arrange.allow_rotations)
        .with_cli_align_to_y_axis(args.arrange.align_to_y_axis)
        .with_cli_load_placement(true)
        .with_enable_timelapse(args.enable_timelapse)
        .with_tree_support_diagnostic(&crate::diagnostics::tree_support_diagnostic);
    let processed = project.slice_plain_3mf_for_export(
        LoadSettingsSliceRequest {
            filename,
            catalog_json: None,
            loaded_sources: presets.loaded_sources,
            uptodate: false,
            settings: presets.settings,
            filaments: presets.filaments,
            plate: Some(1),
            overrides,
            placement: ares_core::Placement::None,
            orient: args.orient == Some(1),
            sliced_plate: plate,
        },
        context,
    );
    let sliced = processed.and_then(|processed| {
        super::archive::publish_plate(
            (args.outputdir.as_deref(), None, &mut args.diagnostics),
            (1, &processed.gcode, plate),
            (args.no_check, strict),
        )?;
        Ok(processed)
    });
    let processed = match sliced {
        Ok(processed) => processed,
        Err(error) if is_plate_error(&error) => {
            return Err(plate_failure(
                error,
                report,
                (1, std::mem::take(plate), Vec::new()),
                (&mut args.diagnostics, args.outputdir.as_deref(), None),
                (args.no_check, strict),
            ));
        }
        Err(error) => return Ok(Err(error)),
    };
    let first_object_id = ares_core::print_object_id(count, count, false, !args.arrange.disabled());
    Ok(ares_core::export_sliced_3mf(
        &[],
        filename,
        processed,
        first_object_id,
        (args.min_save, catalog.as_ref(), &args.model_metadata()),
    ))
}
