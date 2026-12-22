//! `Print.cpp:1499–1584`: post-plan compacted tower clearance from actual extrusions.

use super::{Data, result::ToolChangeResult};
use crate::{
    ProcessPrintSequence, SliceError,
    print::validate::compacted_tower::{ActualLayer, ActualTowerInput, validate_actual},
    project_slice::perimeters::classic::traversal::PreparedPostClassicTraversal,
};

impl Data {
    pub(in crate::project_slice::gcode_emit) fn validate_compacted_clearance(
        &self,
        traversal: &PreparedPostClassicTraversal,
    ) -> Result<(), SliceError> {
        let settings = &traversal.resolved.views.full;
        if !super::sparse_layers_skipped(settings)
            || settings.process.print.print_sequence != ProcessPrintSequence::ByLayer
            || self.changes.is_empty()
            || traversal.resolved.objects.is_empty()
        {
            return Ok(());
        }
        let layers = self
            .changes
            .iter()
            .map(|layer| actual_layer(layer))
            .collect();
        validate_actual(
            &traversal.project,
            &traversal.resolved,
            traversal.scale,
            &ActualTowerInput {
                type1: self.type1,
                rib_offset: self.rib_offset,
                layers,
            },
        )
    }
}

fn actual_layer(layer: &[ToolChangeResult]) -> Option<ActualLayer> {
    let front = layer.first()?;
    let sparse = layer.len() == 1 && front.initial_tool == front.new_tool;
    let points = if sparse {
        Vec::new()
    } else {
        layer_points(layer)
    };
    Some(ActualLayer {
        sparse,
        layer_height: front.layer_height,
        print_z: front.print_z,
        points,
    })
}

fn layer_points(layer: &[ToolChangeResult]) -> Vec<[f32; 2]> {
    let mut points = Vec::new();
    for result in layer {
        points.extend(
            result
                .extrusions
                .iter()
                .enumerate()
                .filter(|&(index, extrusion)| {
                    extrusion.width != 0.0
                        || result
                            .extrusions
                            .get(index + 1)
                            .is_some_and(|next| next.width != 0.0)
                })
                .map(|(_, extrusion)| extrusion.position),
        );
    }
    points
}
