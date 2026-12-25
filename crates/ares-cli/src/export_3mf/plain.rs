use std::path::Path;

use crate::{args::DirectSliceArgs, failure::CliFailure};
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
    let context = SlicerContext::new(0)
        .with_cli_arrange_mode(args.arrange.core_mode())
        .with_cli_arrange_rotations(args.arrange.allow_rotations)
        .with_cli_align_to_y_axis(args.arrange.align_to_y_axis)
        .with_cli_load_placement(true)
        .with_enable_timelapse(args.enable_timelapse)
        .with_tree_support_diagnostic(&crate::diagnostics::tree_support_diagnostic);
    if args.uptodate {
        args.diagnostics
            .variant_misses(None, (presets.settings, presets.loaded_sources));
    }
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
    if let Err(error) = &processed {
        let gcode = args.outputdir.as_ref().map(|_| report);
        super::stl::log_slice_error(&mut args.diagnostics, gcode, 1, error);
    }
    Ok(processed.and_then(|processed| {
        if args.outputdir.is_some() {
            let path = report.with_file_name("plate_1.gcode");
            if let Err(error) = crate::gcode_file_sink::write_loose_gcode(
                None,
                &path,
                &processed.gcode,
                plate,
                &mut args.diagnostics,
            ) {
                args.diagnostics.project_slice_error(None, 1, &error);
                return Err(error);
            }
        }
        let first_object_id =
            ares_core::print_object_id(count, count, false, !args.arrange.disabled());
        ares_core::export_sliced_3mf(
            &[],
            filename,
            processed,
            first_object_id,
            (args.min_save, catalog.as_ref(), &args.model_metadata()),
        )
    }))
}
