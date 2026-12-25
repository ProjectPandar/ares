//! Active layer id and flush flag of `GCode.cpp::process_layer` LayerResult.

use super::schedule::LayerToPrint;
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

pub(super) fn send_transition(
    sink: &mut super::PipelineSink<'_>,
    startup: &mut Vec<u8>,
    first_group: bool,
    (plr, transition_buf): (Vec<u8>, Vec<u8>),
    reset: super::cooling::ResetToolState,
) {
    if first_group {
        startup.extend_from_slice(&plr);
        startup.extend_from_slice(&transition_buf);
    } else {
        // `GCode.cpp:4670-4714,5268`: drain the finished sequential object's
        // `PressureEqualizer` before disabling power-loss recovery and
        // emitting the inter-object transition.
        sink.send(super::Stage1Msg::FinishCooling { flush_fan: true });
        if !plr.is_empty() {
            sink.send(super::Stage1Msg::Direct {
                bytes: plr,
                filter_fan: true,
            });
        }
        if !transition_buf.is_empty() {
            sink.send(super::Stage1Msg::Direct {
                bytes: transition_buf,
                filter_fan: false,
            });
        }
    }
    sink.send(super::Stage1Msg::ResetForObject(reset));
}

pub(super) fn send_layer(
    sink: &mut super::PipelineSink<'_>,
    layer_cap: &mut usize,
    raw: Vec<u8>,
    (layer_index, flush): (usize, bool),
    extrusion_tools: Vec<usize>,
) {
    *layer_cap = (*layer_cap).max(raw.len());
    sink.send(super::Stage1Msg::Layer {
        raw,
        layer_index,
        flush,
        extrusion_tools,
    });
}
