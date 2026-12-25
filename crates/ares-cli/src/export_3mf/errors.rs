use std::path::Path;

use ares_core::SliceError;

use crate::{CliFailure, args::DirectSliceArgs};

use super::{model, stl};

pub(super) struct ExportErrorContext<'a> {
    pub(super) args: &'a mut DirectSliceArgs,
    pub(super) output: &'a Path,
    pub(super) version_report: &'a Path,
    pub(super) loose_gcode: Option<&'a Path>,
    pub(super) sliced: bool,
    pub(super) stl: bool,
    pub(super) stl_selected: bool,
    pub(super) saved_zero: bool,
    pub(super) plain_input: bool,
    pub(super) publish_stl_gcode: bool,
    pub(super) unsliced_export: bool,
    pub(super) upward_report: Vec<String>,
    pub(super) downward_report: Vec<String>,
}

pub(super) fn map_export_error(err: SliceError, mut ctx: ExportErrorContext<'_>) -> CliFailure {
    crate::preset_sources::log_preset_option_failure(&err, Some(&mut ctx.args.diagnostics));
    let slice_failure = |error, output: &Path, _plate_index: u32| {
        crate::failure::slice_error_to_failure(
            error,
            output,
            #[cfg(target_os = "linux")]
            _plate_index,
        )
    };
    match err {
        SliceError::EmptyVolumeAfterUnrotatedArrange { .. }
        | SliceError::EmptyVolumeBeforeApply
        | SliceError::NoSuitableObjects(_)
        | SliceError::EmptySelectedPlate
            if ctx.sliced && ((ctx.stl && !ctx.stl_selected) || ctx.saved_zero) =>
        {
            slice_failure(err, ctx.output, u32::from(!ctx.stl))
        }
        SliceError::MissingProjectPlate(_) | SliceError::InvalidPlateSelection { .. } => {
            slice_failure(err, ctx.output, 0)
                .with_upward_report(std::mem::take(&mut ctx.upward_report))
                .with_downward_report(std::mem::take(&mut ctx.downward_report))
        }
        SliceError::Slicing { .. } | SliceError::WipeTowerOutsidePrintableArea { .. }
            if ctx.args.outputdir.is_some() && (ctx.plain_input || ctx.publish_stl_gcode) =>
        {
            slice_failure(err, ctx.output, 0)
        }
        SliceError::Validate { .. } => crate::failure::slice_error_to_failure_staged(
            err,
            ctx.output,
            #[cfg(target_os = "linux")]
            1,
        ),
        SliceError::ToolpathOutsidePrintableArea { .. } => {
            stl::retained_gcode_failure(err, ctx.loose_gcode, ctx.version_report)
        }
        SliceError::InvalidValuesInProject(_) if ctx.unsliced_export => {
            slice_failure(err, ctx.version_report, 0)
        }
        SliceError::InvalidValuesInProject(_) if ctx.sliced && !ctx.stl => {
            slice_failure(err, ctx.version_report, 0)
                .with_upward_report(std::mem::take(&mut ctx.upward_report))
                .with_downward_report(std::mem::take(&mut ctx.downward_report))
        }
        SliceError::PartlyOutside(_) => slice_failure(err, ctx.output, u32::from(ctx.stl)),
        SliceError::InvalidPrinterTechnology => slice_failure(err, ctx.output, 0),
        SliceError::ProcessNotCompatible => {
            ctx.args.diagnostics.process_not_compatible();
            slice_failure(err, ctx.output, 0)
        }
        SliceError::FilamentSupportCount {
            support_count,
            palette_count,
        }
        | SliceError::FilamentSupportPaletteMismatch {
            support_count,
            palette_count,
        } => {
            ctx.args
                .diagnostics
                .filament_support_palette_mismatch(support_count, palette_count);
            slice_failure(err, ctx.output, 0)
        }
        SliceError::PresetAdmission(_)
        | SliceError::InvalidPresetFile(_)
        | SliceError::FileVersionNotSupported
        | SliceError::PostProcessNotSupported
        | SliceError::UnsupportedPresetSource { .. } => crate::failure::slice_error_to_failure(
            err,
            ctx.version_report,
            #[cfg(target_os = "linux")]
            0,
        ),
        SliceError::InvalidInput(detail)
            if detail == "unsupported 3MF export option --orient"
                || detail == "unsupported 3MF export option --arrange" =>
        {
            CliFailure::project_export(ctx.output, true, detail)
        }
        SliceError::GroundFacePointMiss => crate::direct_stl::ground::point_miss_failure(
            ctx.version_report,
            Some(&mut ctx.args.diagnostics),
        ),
        other => model::import_error(other, &ctx.args.inputs, ctx.output, ctx.version_report),
    }
}
