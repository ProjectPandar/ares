use crate::direct_stl::arrange::DirectArrangeArgs;
use ares_core::{
    ConfigOverrides, LoadSettingsRequest, LoadSettingsSliceRequest, SlicedPlate, SlicerContext,
};

use super::super::options::ExportSliceOptions;
use super::PlateGate;

pub(in super::super) fn stl_context<'a>(
    arrange: &DirectArrangeArgs,
    slice_options: ExportSliceOptions<'_>,
    gate: &PlateGate<'_>,
    custom_gcodes: Option<ares_core::CustomGCodeInfo>,
) -> SlicerContext<'a> {
    let context = SlicerContext::new(0)
        .with_normative_check(slice_options.actions.normative_check)
        .with_skip_modified_gcodes(slice_options.actions.skip_modified_gcodes)
        .with_no_check(gate.no_check)
        .with_allow_mix_temp(gate.allow_mix_temp)
        .with_cli_path_conflict_check()
        .with_cli_warning_admission(gate.strict)
        .with_slicedata_capture(slice_options.export_slicedata.is_some())
        .with_slicedata_load(crate::slice_cache::load_payload(
            slice_options.load_slicedata,
        ))
        .with_export_statistics(slice_options.export_statistics)
        .with_cli_arrange_mode(arrange.core_mode())
        .with_cli_arrange_rotations(arrange.allow_rotations)
        .with_cli_allow_multicolor_oneplate(arrange.allow_multicolor_oneplate)
        .with_cli_align_to_y_axis(arrange.align_to_y_axis)
        .with_tree_support_diagnostic(&crate::diagnostics::tree_support_diagnostic);
    match custom_gcodes {
        Some(info) => context.with_custom_gcodes(0, info),
        None => context,
    }
}

pub(in super::super) fn flush_fallbacks(
    fallbacks: Vec<ares_core::SliceDataFallback>,
    log: &mut crate::diagnostics::DiagnosticLog,
) {
    for event in fallbacks {
        log.slicedata_load_fallback(event);
    }
}

pub(in super::super) fn stl_slice_request<'a>(
    filename: &'a str,
    presets: &LoadSettingsRequest<'a>,
    (placement, orient): (ares_core::Placement, bool),
    sliced_plate: &'a mut SlicedPlate,
    overrides: &'a ConfigOverrides,
) -> LoadSettingsSliceRequest<'a> {
    LoadSettingsSliceRequest {
        filename,
        catalog_json: None,
        loaded_sources: presets.loaded_sources,
        uptodate: false,
        settings: presets.settings,
        filaments: presets.filaments,
        plate: None,
        overrides,
        placement,
        orient,
        sliced_plate,
    }
}
