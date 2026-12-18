use std::collections::BTreeMap;

use crate::{
    CancelToken, SliceError,
    geometry::Polyline,
    parallel::par_range_map_ordered_try,
    project_slice::{
        perimeters::{flow::resolve_nominal_sparse_infill_flow, types::RegionLayerIndex},
        prepare_infill::{
            bridge_over_infill::types::BridgeCandidateObject,
            external_surfaces::PreparedPostExternalSurfaces,
        },
    },
};

use super::super::super::super::sparse_anchoring::{
    AnchoringContext, generate_sparse_infill_polylines_for_anchoring,
};
use super::super::super::anchor_projection;
use super::super::ObjectView;

pub(in super::super) fn prepare_infill_lines(
    predecessor: &PreparedPostExternalSurfaces,
    object_index: usize,
    candidates: &BridgeCandidateObject,
    view: ObjectView<'_>,
    (uses_random_template, cancel): (bool, &CancelToken),
) -> Result<BTreeMap<usize, Vec<Polyline>>, SliceError> {
    cancel.check()?;
    let resolved = predecessor
        .predecessor
        .predecessor
        .print_object_config(object_index)
        .0;
    let (plan, _, _) = view.prelude.as_parts().0.as_parts().0.as_parts();
    // Fill.cpp:1398/1443 gives the anchoring filler the same PrintObject box.
    let grid_bounds = resolved
        .all_regions
        .iter()
        .any(|region| {
            region.sparse_infill_pattern == crate::ProcessInfillPattern::Grid
                && region.fill_multiline.0 > 1
        })
        .then(|| {
            crate::project_slice::fill_entities::print_object_bounds(
                &predecessor.predecessor.predecessor.project.objects()[plan.source_object_index],
                resolved.print_objects[plan.transform_index].transform,
                view.scale,
            )
        });
    let adaptive_fields = &candidates.adaptive_infill_fields;
    let prepare = |candidate_layer: usize, lightning_generator| {
        cancel.check()?;
        let lower_layer = candidate_layer
            .checked_sub(1)
            .expect("bridge candidate always has a lower layer");
        let lines = prepare_anchor_layer(
            predecessor,
            object_index,
            lower_layer,
            view,
            AnchoringContext {
                lightning_generator,
                adaptive_fields,
                grid_bounds,
            },
        )?;
        Ok((lower_layer, lines))
    };
    let lightning_generator = candidates.lightning_generator.as_deref();
    if uses_random_template {
        return candidates
            .surfaces_by_layer
            .keys()
            .map(|&key| prepare(key, lightning_generator))
            .collect();
    }
    let layers = candidates
        .surfaces_by_layer
        .keys()
        .copied()
        .collect::<Vec<_>>();
    // PrintObject.cpp:3374–3385: each candidate's lower layer owns its anchor lines.
    let lines = par_range_map_ordered_try(layers.len(), cancel, |index| {
        prepare(layers[index], lightning_generator)
    })?;
    Ok(lines.into_iter().collect())
}

fn prepare_anchor_layer(
    predecessor: &PreparedPostExternalSurfaces,
    object_index: usize,
    lower_layer: usize,
    view: ObjectView<'_>,
    context: AnchoringContext<'_>,
) -> Result<Vec<Polyline>, SliceError> {
    let ObjectView {
        horizontal,
        prelude,
        nozzles,
        scale,
        object_options,
        ..
    } = view;
    let (_, inputs) = prelude.as_parts();
    let region_count = prelude.as_parts().0.as_parts().0.as_parts().2.len();
    for region_index in 0..region_count {
        let slot = prelude.region_layer_record_index(RegionLayerIndex {
            region_index,
            layer_index: lower_layer,
        });
        let input = match (&inputs[slot], &horizontal.records[slot]) {
            (Some(input), Some(_)) => input,
            (None, None) => continue,
            _ => unreachable!("bridge anchor records remain aligned"),
        };
        let region = prelude.region_options(input);
        if region.sparse_infill_density.0 == 0.0 {
            continue;
        }
        let nominal_flow = resolve_nominal_sparse_infill_flow(region, object_options, nozzles)?;
        anchor_projection::validate(region, nominal_flow.spacing, scale)?;
    }
    generate_sparse_infill_polylines_for_anchoring(predecessor, object_index, lower_layer, context)
}
