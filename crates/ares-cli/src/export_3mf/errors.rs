use std::path::Path;

use ares_core::SliceError;

use crate::{CliFailure, args::DirectSliceArgs};

use super::model;

pub(super) struct ExportErrorContext<'a> {
    pub(super) args: &'a mut DirectSliceArgs,
    pub(super) output: &'a Path,
    pub(super) version_report: &'a Path,
    pub(super) sliced: bool,
    pub(super) stl: bool,
    pub(super) stl_selected: bool,
    pub(super) saved_zero: bool,
    pub(super) plain_sliced: bool,
    pub(super) multi_sliced: bool,
    pub(super) unsliced_export: bool,
    pub(super) upward_report: Vec<String>,
    pub(super) downward_report: Vec<String>,
}

pub(super) fn map_export_error(err: SliceError, mut ctx: ExportErrorContext<'_>) -> CliFailure {
    crate::preset_sources::log_preset_option_failure(&err, Some(&mut ctx.args.diagnostics));
    let selected_plate = ctx
        .args
        .selection
        .filter(|&plate| plate > 0)
        .map_or(1, |plate| plate as u32);
    let slice_failure = |error, output: &Path, _plate_index: u32| {
        crate::failure::slice_error_to_failure(
            error,
            output,
            #[cfg(target_os = "linux")]
            _plate_index,
        )
    };
    let preset_refusal = crate::failure::is_preset_stage_error(&err)
        || matches!(
            &err,
            SliceError::PresetAdmission(_)
                | SliceError::InvalidPresetFile(_)
                | SliceError::LoadedFilamentsExceedProject { .. }
                | SliceError::FileVersionNotSupported
                | SliceError::PostProcessNotSupported
                | SliceError::UnsupportedPresetSource { .. }
        );
    let failure = match err {
        SliceError::EmptyVolumeAfterUnrotatedArrange { .. }
        | SliceError::EmptyVolumeBeforeApply
        | SliceError::NoSuitableObjects(_)
        | SliceError::EmptySelectedPlate
            if ctx.sliced
                && ((ctx.stl && !ctx.stl_selected)
                    || ctx.plain_sliced
                    || ctx.saved_zero
                    || ctx.multi_sliced) =>
        {
            // OrcaSlicer.cpp:6572,7050 records the active plate (`index + 1`).
            slice_failure(err, ctx.version_report, selected_plate)
        }
        SliceError::MissingProjectPlate(_) | SliceError::InvalidPlateSelection { .. } => {
            slice_failure(err, ctx.version_report, 0)
                .with_upward_report(std::mem::take(&mut ctx.upward_report))
                .with_downward_report(std::mem::take(&mut ctx.downward_report))
        }
        SliceError::Validate { .. } => crate::failure::slice_error_to_failure_staged(
            err,
            ctx.version_report,
            #[cfg(target_os = "linux")]
            selected_plate,
        ),
        SliceError::InvalidValuesInProject(_) if ctx.unsliced_export => {
            slice_failure(err, ctx.version_report, 0)
                .with_upward_report(std::mem::take(&mut ctx.upward_report))
                .with_downward_report(std::mem::take(&mut ctx.downward_report))
        }
        SliceError::InvalidValuesInProject(_) => slice_failure(err, ctx.version_report, 0)
            .with_upward_report(std::mem::take(&mut ctx.upward_report))
            .with_downward_report(std::mem::take(&mut ctx.downward_report)),
        SliceError::NoPrintableObjectsAfterSkip { .. } => slice_failure(err, ctx.version_report, 1),
        SliceError::PartlyOutside(_) => slice_failure(
            err,
            ctx.version_report,
            if ctx.sliced { selected_plate } else { 0 },
        ),
        SliceError::InvalidScaleRatio(_) => {
            ctx.args
                .diagnostics
                .error(format_args!("Invalid params:{err}"));
            slice_failure(err, ctx.version_report, 0)
        }
        SliceError::MachineSwitchDefaultProcess { .. } => slice_failure(err, ctx.version_report, 0)
            .with_upward_report(std::mem::take(&mut ctx.upward_report)),
        err if crate::failure::is_preset_stage_error(&err) => {
            crate::failure::preset_stage_failure(err, &mut ctx.args.diagnostics, ctx.version_report)
        }
        SliceError::Slicing { .. }
        | SliceError::FilamentHeadGrouping { .. }
        | SliceError::WipeTowerOutsidePrintableArea { .. }
        | SliceError::CustomGCode { .. } => slice_failure(err, ctx.version_report, selected_plate),
        SliceError::MixedFilamentInvalid { .. } => {
            ctx.args.diagnostics.project_slice_error(None, 0, &err);
            slice_failure(err, ctx.version_report, 0)
                .with_upward_report(std::mem::take(&mut ctx.upward_report))
        }
        SliceError::RepetitionsOfAllPlates | SliceError::RepetitionsPlateOutOfRange { .. } => {
            ctx.args.diagnostics.project_slice_error(None, 0, &err);
            slice_failure(err, ctx.version_report, 0)
                .with_upward_report(std::mem::take(&mut ctx.upward_report))
                .with_downward_report(std::mem::take(&mut ctx.downward_report))
        }
        SliceError::PresetAdmission(_)
        | SliceError::InvalidPresetFile(_)
        | SliceError::LoadedFilamentsExceedProject { .. }
        | SliceError::FileVersionNotSupported
        | SliceError::PostProcessNotSupported
        | SliceError::UnsupportedPresetSource { .. } => crate::failure::slice_error_to_failure(
            err,
            ctx.version_report,
            #[cfg(target_os = "linux")]
            0,
        ),
        SliceError::InvalidInput(detail) if detail == "unsupported 3MF export option --orient" => {
            CliFailure::project_export(ctx.version_report, true, detail)
        }
        SliceError::GroundFacePointMiss => crate::direct_stl::ground::point_miss_failure(
            ctx.version_report,
            Some(&mut ctx.args.diagnostics),
        ),
        other => model::import_error(other, &ctx.args.inputs, ctx.output, ctx.version_report),
    };
    let failure = if ctx.upward_report.is_empty() || preset_refusal {
        failure
    } else {
        failure.with_upward_report(std::mem::take(&mut ctx.upward_report))
    };
    if ctx.downward_report.is_empty() {
        failure
    } else {
        failure.with_downward_report(std::mem::take(&mut ctx.downward_report))
    }
}
