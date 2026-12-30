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

pub(super) fn export(
    args: &mut DirectSliceArgs,
    (bytes, filename, preloaded): (std::sync::Arc<Vec<u8>>, &str, Option<CliPresetProject>),
    presets: LoadSettingsRequest<'_>,
    (overrides, plate, pipe): (
        &ares_core::ConfigOverrides,
        &mut SlicedPlate,
        &crate::progress_pipe::ProgressPipe,
    ),
    (report, warnings): (&Path, &mut crate::PositionalWarnings),
) -> Result<Result<Vec<u8>, SliceError>, CliFailure> {
    let project = match preloaded {
        Some(project) => project,
        None => match CliPresetProject::open(bytes, args.allow_newer_file, filename) {
            Ok(project) => project,
            Err(error) => return Ok(Err(error)),
        },
    };
    if !project.is_plain_model_3mf() || ares_core::is_saved_project_input(project.input(), filename)
    {
        return Err(super::unsupported_option(report, "--slice"));
    }
    let is_bbl_family = project.is_bbl_family_3mf();
    let Some(model) = project.project() else {
        return Err(super::unsupported_option(report, "--slice"));
    };
    let custom_gcodes = crate::custom_gcodes::read(
        args.project_actions.load_custom_gcodes.as_deref(),
        report,
        args.project_actions.skip_modified_gcodes,
    )?;
    crate::downward::reject_stl_targets(&args.project_actions, report, warnings)?;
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
    crate::direct_stl::repetitions::admit(args, report)?;
    let resources = crate::installed_resources::resolve(None)?;
    let catalog = crate::project_presets::sliced_export_catalog(&resources, None, None)?;
    let strict = args.strict_enabled();
    let no_check = args.slice_no_check();
    let capture_slicedata = args.slice_export_slicedata().is_some();
    let load_slicedata = crate::slice_cache::load_payload(args.slice_load_slicedata());
    let fallbacks = std::cell::RefCell::new(Vec::new());
    let log_slicedata = |event| fallbacks.borrow_mut().push(event);
    let gcode = crate::diagnostics::GcodeRecorder::new(args.outputdir.clone());
    let log_gcode = gcode.callback();
    if args.uptodate {
        args.diagnostics
            .variant_misses(None, (presets.settings, presets.loaded_sources));
    }
    let mut log_warning = |warning: &ares_core::ValidationWarning| {
        // OrcaSlicer.cpp:7043-7046.
        args.diagnostics
            .warning(format_args!("got warnings: {}", warning.message));
    };
    let context = SlicerContext::new(0)
        .with_normative_check(args.project_actions.normative_check)
        .with_skip_modified_gcodes(args.project_actions.skip_modified_gcodes)
        .with_slicedata_capture(capture_slicedata)
        .with_slicedata_load(load_slicedata)
        .with_export_statistics(args.export_statistics)
        .with_cli_slicedata_fallback(&log_slicedata)
        .with_no_check(no_check)
        .with_allow_mix_temp(args.allow_mix_temp)
        .with_cli_path_conflict_check()
        .with_cli_warning_admission(strict)
        .with_validation_warning(&mut log_warning)
        .with_gcode_diagnostic(&log_gcode)
        .with_cli_arrange_mode(args.arrange.core_mode())
        .with_cli_arrange_rotations(args.arrange.allow_rotations)
        .with_cli_align_to_y_axis(args.arrange.align_to_y_axis)
        .with_cli_allow_multicolor_oneplate(args.arrange.allow_multicolor_oneplate)
        .with_cli_load_placement(true)
        .with_cli_skip_objects(&args.skip_objects)
        .with_cli_ensure_on_bed(args.ensure_on_bed == Some(true))
        .with_cli_saved_transforms(args.saved_transform.ordered())
        .with_enable_timelapse(args.enable_timelapse)
        .with_tree_support_diagnostic(&crate::diagnostics::tree_support_diagnostic)
        .with_orientation_diagnostic(&crate::orientation::print);
    let context = match custom_gcodes {
        Some(info) => context.with_custom_gcodes(0, info),
        None => context,
    };
    let mut progress = pipe.begin_slice();
    let context = crate::progress_pipe::with_callback(context, &mut progress);
    // OrcaSlicer.cpp:1767,5051-5066: BBL-family 3MFs disable auto-arrange unless forced.
    let arranged = match args.arrange.core_mode() {
        ares_core::CliArrangeMode::Disable => false,
        ares_core::CliArrangeMode::Force => true,
        ares_core::CliArrangeMode::Auto => !is_bbl_family,
    };
    let base_first_object_id = ares_core::print_object_id_for_project(model, arranged);
    let processed = project.slice_plain_3mf_for_export(
        LoadSettingsSliceRequest {
            filename,
            catalog_json: None,
            loaded_sources: presets.loaded_sources,
            uptodate: false,
            settings: presets.settings,
            filaments: presets.filaments,
            plate: args
                .selection
                .filter(|&selection| selection > 0)
                .map(|selection| selection as u32),
            overrides,
            placement: ares_core::Placement::None,
            orient: args.orient == Some(1),
            sliced_plate: plate,
        },
        context,
    );
    gcode.flush(&mut args.diagnostics);
    for event in fallbacks.into_inner() {
        args.diagnostics.slicedata_load_fallback(event);
    }
    let sliced = processed.and_then(|processed| {
        super::archive::publish_plate(
            (args.outputdir.as_deref(), None, &mut args.diagnostics),
            (1, &processed.gcode, plate),
            (no_check, strict),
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
                (no_check, strict),
            ));
        }
        Err(error) => {
            super::options::log_non_plate_error(
                &mut args.diagnostics,
                args.outputdir.as_deref(),
                1,
                &error,
            );
            return Ok(Err(error));
        }
    };
    pipe.plate_finished();
    if args.export_statistics
        && let Some(dir) = args
            .outputdir
            .as_deref()
            .filter(|path| !path.as_os_str().is_empty())
    {
        crate::statistics::write_sidecar(&dir.join("plate_1.gcode"), &processed.result, 1, plate)?;
    }
    let export_slicedata = args.slice_export_slicedata().map(Path::to_path_buf);
    let tab_slicedata = args.diagnostics.debug_level() >= 4;
    crate::slice_cache::export(
        export_slicedata.as_deref(),
        1,
        report,
        plate,
        tab_slicedata,
        &mut args.diagnostics,
    )?;
    let repair_offset = processed
        .archive
        .as_ref()
        .map_or(0, |archive| archive.repair_id_offset());
    let first_object_id = base_first_object_id + repair_offset;
    Ok(ares_core::export_sliced_3mf(
        &[],
        filename,
        processed,
        first_object_id,
        (args.min_save, catalog.as_ref(), &args.model_metadata()),
    ))
}
