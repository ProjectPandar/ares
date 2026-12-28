use crate::{GenerationMetadata, ProcessedGCode, SliceError};

use super::perimeters::layer_region::PreparedPostPerimeters;
use super::slicedata::load::LoadedPlateState;
use super::{ArchiveSource, SlicedPlate, gcode_emit, island_print_order, slicedata};

pub(in crate::project_slice) fn slice_plate(
    generation: (GenerationMetadata, bool),
    context: &mut crate::SlicerContext<'_>,
    outputs: (
        Option<&mut SlicedPlate>,
        Option<&mut Vec<crate::gcode_processor::CustomGCodeItem>>,
    ),
    archive: Option<ArchiveSource>,
    prepare: impl FnOnce(
        Option<&mut SlicedPlate>,
        &mut crate::SlicerContext<'_>,
    ) -> Result<PreparedPostPerimeters, SliceError>,
) -> Result<ProcessedGCode, SliceError> {
    let mut gcode = Vec::new();
    let streamed =
        super::slice_plate_to_sink(generation, (context, &mut gcode), outputs, archive, prepare)?;
    Ok(streamed.into_processed(gcode))
}

#[inline(never)]
pub(super) fn consume_post_island_print_order(
    mut prepared: island_print_order::PreparedPostIslandPrintOrder,
    generation: (GenerationMetadata, bool),
    (context, sink): (&mut crate::SlicerContext, &mut dyn crate::GCodeSink),
    warnings: &mut Vec<crate::PrintWarning>,
    capture: (Option<ArchiveSource>, Option<&mut SlicedPlate>),
) -> Result<crate::StreamedGCode, SliceError> {
    let mut output = gcode_emit::emit_to_sink(
        &mut prepared,
        generation,
        (context, sink),
        warnings,
        capture,
    )?;
    output.result.apply_filament_config(prepared.filament());
    Ok(output)
}

pub(super) fn report_warnings<T>(
    result: &Result<T, SliceError>,
    warnings: &[crate::PrintWarning],
    report: Option<&mut SlicedPlate>,
) {
    let reported = result.is_ok()
        || matches!(
            result.as_ref(),
            Err(SliceError::Slicing {
                export_started: true,
                ..
            } | SliceError::SlicingWarningsRejected
                | SliceError::CustomGCode { .. })
        );
    if reported && let Some(report) = report {
        report.warnings.clear();
        report.warnings.extend_from_slice(warnings);
    }
}

pub(super) fn emit_loaded(
    state: LoadedPlateState,
    generation: (GenerationMetadata, bool),
    (context, sink): (&mut crate::SlicerContext<'_>, &mut dyn crate::GCodeSink),
    (sliced_plate, plate_custom_gcodes): (
        Option<&mut SlicedPlate>,
        Option<&mut Vec<crate::gcode_processor::CustomGCodeItem>>,
    ),
    archive: Option<ArchiveSource>,
) -> Result<crate::StreamedGCode, SliceError> {
    let ordered = slicedata::load::build(state, context)?;
    if let Some(custom_gcodes) = plate_custom_gcodes {
        *custom_gcodes = ordered.plate_custom_gcodes();
    }
    let mut warnings = Vec::new();
    let output = consume_post_island_print_order(
        ordered,
        generation,
        (context, sink),
        &mut warnings,
        (archive, None),
    );
    report_warnings(&output, &warnings, sliced_plate);
    let mut output = output?;
    output.warnings = warnings;
    Ok(output)
}
