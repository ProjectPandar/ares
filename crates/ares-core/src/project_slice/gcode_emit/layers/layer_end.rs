//! Layer-end timelapse + retraction tail for a chunk's last object entry
//! (`GCode.cpp:5527-5546`).

use super::super::{SliceError, append_layer_end_timelapse, motion, timelapse};

/// Start-insert result and traditional-mode gate for the layer-end
/// `insert_timelapse_gcode` path (`GCode.cpp:5171-5178`).
pub(super) struct LayerTimelapse {
    pub(super) timelapse_inserted: bool,
    pub(super) traditional_timelapse: bool,
}

pub(super) fn emit(
    output: &mut Vec<u8>,
    state: &mut motion::EmitState,
    LayerTimelapse {
        timelapse_inserted,
        traditional_timelapse,
    }: LayerTimelapse,
    timelapse_context: timelapse::Context<'_>,
) -> Result<(), SliceError> {
    state.layer_end_emitted = true;
    // `GCode.cpp:8193`: publish the inline insert before the layer-end tail.
    state.has_insert_timelapse_gcode |= state.farthest_point.inserted_this_layer;
    append_farthest_fallback(output, state, timelapse_context)?;
    // The layer-end timelapse sequence closes every layer chunk
    // (`GCode.cpp:5527-5546`), after all of the chunk's objects.
    if timelapse_inserted || state.has_insert_timelapse_gcode {
        motion::defer_layer_retraction(state);
    } else {
        motion::end_layer_for_timelapse(output, state);
    }
    append_layer_end_timelapse(
        output,
        state,
        timelapse_inserted,
        traditional_timelapse,
        timelapse_context,
    )
}

/// Emit the layer-end tail when no object/support/raft entry already did.
pub(super) fn emit_if_missing(
    output: &mut Vec<u8>,
    state: &mut motion::EmitState,
    traditional_timelapse: bool,
    timelapse_context: timelapse::Context<'_>,
) -> Result<(), SliceError> {
    if state.layer_end_emitted {
        return Ok(());
    }
    emit(
        output,
        state,
        LayerTimelapse {
            timelapse_inserted: false,
            traditional_timelapse,
        },
        timelapse_context,
    )
}

/// `GCode.cpp:8192-8206`: a photo-head target that the inline hook missed.
pub(super) fn append_farthest_fallback(
    output: &mut Vec<u8>,
    state: &mut motion::EmitState,
    context: timelapse::Context<'_>,
) -> Result<bool, SliceError> {
    if !state.farthest_point.targets_photo_head()
        || state.farthest_point.inserted_this_layer
        || state.has_insert_timelapse_gcode
    {
        return Ok(false);
    }
    if state.options.retract_when_changing_layer {
        motion::prepare_traditional_timelapse(output, state);
    }
    motion::append_object_start(output, state);
    timelapse::append_and_track(output, state, context)?;
    state.has_insert_timelapse_gcode = true;
    Ok(true)
}
