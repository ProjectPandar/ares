//! First-chunk print preamble — the start-of-print g-code plus the
//! trailing-XY tracking upstream needs for the brim split
//! (`GCode.cpp:3139-3140`, `:5693`).

use super::super::{
    GenerationMetadata, SliceError, footprint, layer_gcode, motion, tags::Tags, trailing_gcode_xy,
};
use crate::project_slice::perimeters::classic::traversal::types::PreparedPostClassicTraversal;

pub(super) fn emit(
    output: &mut Vec<u8>,
    state: &mut motion::EmitState,
    traversal: &PreparedPostClassicTraversal,
    metadata: GenerationMetadata,
    first_layer_bounds: Option<footprint::FirstLayerBounds>,
) -> Result<usize, SliceError> {
    if Tags::of(traversal).is_bbl()
        || !state
            .wipe_tower
            .as_ref()
            .is_some_and(|tower| tower.priming_enabled())
    {
        layer_gcode::append_print_preamble(output, state, traversal, metadata, first_layer_bounds)?;
    }
    // Upstream's writer does NOT know the Z after the start g-code
    // (`GCode.cpp:3139-3140`), so `writer_z` stays unset
    // (`GCode.cpp:5693`). The brim split target uses the nozzle XY
    // the start g-code left — track it in live gcode coordinates, plus the
    // writer's plate offset (`GCode.cpp:4546-4548`).
    if let Some((x, y)) = trailing_gcode_xy(output) {
        let [offset_x, offset_y] = state.xy_offset_f32();
        state.x = x + f64::from(offset_x);
        state.y = y + f64::from(offset_y);
    }
    motion::exclusion::capture_startup_position(output, state);
    Ok(output.len())
}
