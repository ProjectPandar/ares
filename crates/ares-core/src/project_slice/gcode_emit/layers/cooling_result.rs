//! Active layer id and flush flag of `GCode.cpp::process_layer` LayerResult.

use super::{
    super::{cooling::CoolingState, fan_chunks::LayerChunks},
    schedule::LayerToPrint,
};
use crate::project_slice::{
    perimeters::classic::traversal::PreparedPostClassicTraversal,
    support_material::InstalledSupportLayer,
};

pub(super) fn metadata(
    entries: &[LayerToPrint],
    traversal: &PreparedPostClassicTraversal,
    support: &[Vec<InstalledSupportLayer>],
    last_layer: bool,
) -> (usize, bool) {
    let object = entries.iter().find(|entry| entry.object_layer.is_some());
    let first_support = entries
        .iter()
        .find(|entry| entry.support_layer.is_some() || entry.raft_layer.is_some());
    if object.is_none() && first_support.is_none() {
        return (0, true);
    }
    let support_id = first_support.map(|entry| {
        entry
            .raft_layer
            .unwrap_or_else(|| support[entry.object_index][entry.support_layer.unwrap()].id)
    });
    let raft = first_support.is_some_and(|entry| {
        let parameters = traversal.objects[entry.object_index].slicing_parameters();
        support_id.unwrap() < parameters.base_raft_layers + parameters.interface_raft_layers
    });
    let layer_id = object.map_or_else(
        || support_id.expect("layer chunk has an active object or support layer"),
        |entry| {
            traversal.objects[entry.object_index].physical_layers()[entry.object_layer.unwrap()].id
        },
    );
    (layer_id, object.is_some() || raft || last_layer)
}

pub(super) fn finish_layer(
    cooling: &mut CoolingState,
    fan_chunks: &mut LayerChunks,
    output: &mut Vec<u8>,
    layer_start: usize,
    flush: bool,
) {
    cooling.finish_layer(output, layer_start, flush);
    fan_chunks.record_flush(output.len());
}

pub(super) fn empty_layer(
    cooling: &mut CoolingState,
    fan_chunks: &mut LayerChunks,
    output: &mut Vec<u8>,
    layer_index: usize,
    last_layer: bool,
) {
    cooling.empty_layer(output, layer_index, last_layer);
    fan_chunks.record_flush(output.len());
}

/// `GCode.cpp:4670-4714,5268` + `3359-3367`: drain the finished sequential
/// object's `PressureEqualizer` before disabling power-loss recovery and
/// emitting the inter-object transition.
pub(super) fn finish_object(
    cooling: &mut CoolingState,
    fan_chunks: &mut LayerChunks,
    state: &mut super::super::motion::EmitState,
    output: &mut Vec<u8>,
) {
    cooling.finish(output);
    fan_chunks.record_flush(output.len());
    output.extend_from_slice(
        crate::gcode_power_loss_recovery::finish_command(
            state.tags.is_bbl(),
            state.options.gcode_flavor,
            state.options.gcode_comments,
            state.power_loss_recovery,
        )
        .as_bytes(),
    );
    state.power_loss_recovery = Default::default();
}
