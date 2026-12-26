use std::path::Path;

use ares_core::{CliSavedProjectTransform, CustomGCodeInfo, DownwardMachine, SlicerContext};

use crate::{
    CliFailure,
    args::{DirectSliceArgs, ProjectActionArgs},
    direct_stl::arrange::DirectArrangeArgs,
};

/// Disjoint borrow of CLI options needed to build a saved-export `SlicerContext`
/// while `args.diagnostics` stays mutably borrowed for callbacks.
pub(super) struct SavedContextOptions<'a> {
    pub(super) actions: &'a ProjectActionArgs,
    pub(super) arrange: &'a DirectArrangeArgs,
    pub(super) transforms: &'a [CliSavedProjectTransform],
    pub(super) metadata: &'a [(String, String)],
    pub(super) no_check: bool,
    pub(super) strict: bool,
    pub(super) allow_mix_temp: bool,
    pub(super) orient: bool,
    pub(super) skip_objects: &'a [i32],
    pub(super) repetitions: i32,
    pub(super) ensure_on_bed: bool,
    pub(super) enable_timelapse: bool,
    pub(super) max_triangle_count: i32,
    pub(super) export_slicedata: Option<&'a Path>,
    pub(super) load_slicedata: Option<&'a Path>,
    pub(super) export_statistics: bool,
}

/// Loads `--load-custom-gcodes` before upward/downward reporting (`OrcaSlicer.cpp:4102-4116`).
pub(super) fn load_custom_gcodes(
    args: &DirectSliceArgs,
    version_report: &Path,
    is_bbl_family: bool,
    selection: i32,
) -> Result<Option<(i32, CustomGCodeInfo)>, CliFailure> {
    let Some(info) = crate::custom_gcodes::read(
        args.project_actions.load_custom_gcodes.as_deref(),
        version_report,
        false,
    )?
    else {
        return Ok(None);
    };
    let plate_index = if is_bbl_family {
        (selection - 1).max(0)
    } else {
        0
    };
    Ok(Some((plate_index, info)))
}

/// Applies the shared CLI project-action and slicing options onto a saved-export `SlicerContext`.
pub(super) fn apply_slice_options<'a>(
    options: SavedContextOptions<'a>,
    targets: &'a [DownwardMachine],
    downward_report: &'a mut Vec<String>,
    custom_gcodes: Option<(i32, CustomGCodeInfo)>,
) -> SlicerContext<'a> {
    let context = SlicerContext::new(0)
        .with_normative_check(options.actions.normative_check)
        .with_skip_modified_gcodes(options.actions.skip_modified_gcodes)
        .with_downward_check(targets, downward_report)
        .with_tree_support_diagnostic(&crate::diagnostics::tree_support_diagnostic)
        .with_cli_arrange_mode(options.arrange.core_mode())
        .with_cli_arrange_rotations(options.arrange.allow_rotations)
        .with_cli_allow_multicolor_oneplate(options.arrange.allow_multicolor_oneplate)
        .with_cli_manual_filament_check()
        .with_no_check(options.no_check)
        .with_allow_mix_temp(options.allow_mix_temp)
        .with_cli_path_conflict_check()
        .with_cli_warning_admission(options.strict)
        .with_cli_align_to_y_axis(options.arrange.align_to_y_axis)
        .with_cli_orient(options.orient)
        .with_cli_skip_objects(options.skip_objects)
        .with_cli_repetitions(options.repetitions)
        .with_cli_ensure_on_bed(options.ensure_on_bed)
        .with_cli_saved_transforms(options.transforms)
        .with_enable_timelapse(options.enable_timelapse)
        .with_model_metadata(options.metadata)
        .with_max_triangle_count(options.max_triangle_count)
        .with_slicedata_capture(options.export_slicedata.is_some())
        .with_slicedata_load(crate::slice_cache::load_payload(options.load_slicedata))
        .with_export_statistics(options.export_statistics);
    match custom_gcodes {
        Some((plate, info)) => context.with_custom_gcodes(plate, info),
        None => context,
    }
}

pub(in super::super) fn auto_arrange_saved(
    args: &DirectSliceArgs,
    stl: bool,
    sliced: bool,
    models: &[(std::sync::Arc<Vec<u8>>, &str)],
) -> bool {
    if stl || sliced || args.inputs.len() != 1 {
        return false;
    }
    let Some((input, filename)) = models.first() else {
        return args.arrange.forced();
    };
    if !ares_core::is_saved_project_input(input, filename) {
        return args.arrange.forced();
    }
    let marked = ares_core::saved_project_is_bbl_family(input);
    args.arrange.forced() || (!args.arrange.disabled() && !marked)
}
