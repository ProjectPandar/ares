use crate::{ProcessPerimeterGenerator, project::effective_config::types::ResolvedProjectObject};

use super::{
    super::compensation::PostCompensationPrintObject,
    types::{
        PerimeterDispatch, PerimeterInputRecord, PostPerimeterInputPrintObject,
        PreparedObjectFlows, RegionLayerIndex,
    },
};

const EPSILON: f64 = 1e-4;

pub(in crate::project_slice) fn prepare_perimeter_contexts(
    objects: Vec<PostCompensationPrintObject>,
    flows: Vec<PreparedObjectFlows>,
    resolved_objects: &[ResolvedProjectObject],
    (spiral_mode, reuse_shared, scale, filament_map): (
        bool,
        bool,
        crate::geometry::CoordinateScale,
        &[crate::OrcaInt],
    ),
    cancel: &crate::CancelToken,
) -> Result<Vec<PostPerimeterInputPrintObject>, crate::SliceError> {
    let layout = crate::project_slice::shared::SharedLayout::new(resolved_objects, reuse_shared);
    let contexts = resolved_objects
        .iter()
        .flat_map(|resolved| {
            resolved
                .print_objects
                .iter()
                .enumerate()
                .map(move |(transform_index, _)| (resolved, transform_index))
        })
        .filter(|(resolved, transform_index)| {
            layout.keeps(resolved.source_object_index, *transform_index)
        })
        .collect::<Vec<_>>();
    assert_eq!(objects.len(), flows.len());
    assert_eq!(objects.len(), contexts.len());

    objects
        .into_iter()
        .zip(flows)
        .zip(contexts)
        .map(|((mut object, flows), (resolved, transform_index))| {
            cancel.check()?;
            super::anchor_bridges::apply(&mut object, &flows, scale, cancel)?;
            let records = prepare_object_contexts(
                &object,
                &flows,
                resolved,
                transform_index,
                spiral_mode,
                cancel,
            )?;
            let (post_regions, _) = object.as_parts();
            let (plan, _, regions) = post_regions.as_parts();
            let mut groups =
                super::groups::prepare(regions, plan.layers.len(), filament_map, cancel)?;
            super::groups::overhangs::apply(&object, &flows, scale, &mut groups, cancel)?;
            super::groups::merge(regions, &mut groups, cancel)?;
            let mut record_groups = vec![None; records.len()];
            for (group_index, group) in groups.iter().enumerate() {
                for member in &group.members {
                    record_groups[member.region_index * plan.layers.len() + member.layer_index] =
                        Some(group_index);
                }
            }
            Ok(PostPerimeterInputPrintObject {
                object,
                records,
                groups,
                record_groups,
            })
        })
        .collect()
}

#[allow(clippy::too_many_arguments)]
fn prepare_object_contexts(
    object: &PostCompensationPrintObject,
    flows: &PreparedObjectFlows,
    resolved: &ResolvedProjectObject,
    transform_index: usize,
    global_spiral_mode: bool,
    cancel: &crate::CancelToken,
) -> Result<Vec<Option<PerimeterInputRecord>>, crate::SliceError> {
    let (post_region, _) = object.as_parts();
    let (plan, _, regions) = post_region.as_parts();
    assert_eq!(plan.source_object_index, resolved.source_object_index);
    assert_eq!(plan.transform_index, transform_index);
    assert_eq!(plan.layers.len() * regions.len(), flows.layers.len());
    let mut flow_layers = flows.layers.iter();
    let mut records = Vec::with_capacity(plan.layers.len() * regions.len());
    for (region_index, region) in regions.iter().enumerate() {
        let (region_id, region_options, layers) = region.as_parts();
        assert_eq!(plan.layers.len(), layers.len());
        let model_rotation_rad = if region_options.align_infill_direction_to_model.0 {
            let (m00, m10) = resolved.print_objects[transform_index]
                .transform
                .first_xy_column();
            m10.atan2(m00)
        } else {
            0.0
        };
        // `LayerRegion.cpp:121`: `size_t(region_config.bottom_shell_layers.value)` casts signed int.
        let bottom_shell_layers = region_options.bottom_shell_layers.0 as usize;
        for (layer_index, ((layer, region_layer), flows)) in plan
            .layers
            .iter()
            .zip(layers)
            .zip(flow_layers.by_ref())
            .enumerate()
        {
            cancel.check()?;
            if region_layer.surfaces().is_empty() {
                records.push(None);
                continue;
            }
            let flow = (*flows).expect("nonempty region layer has perimeter flows");
            records.push(Some({
                let upper_layer_index =
                    (layer_index + 1 < plan.layers.len()).then_some(layer_index + 1);
                let lower_same_region =
                    layer_index
                        .checked_sub(1)
                        .map(|layer_index| RegionLayerIndex {
                            region_index,
                            layer_index,
                        });
                let spiral_mode = global_spiral_mode
                    && layer.id >= bottom_shell_layers
                    && layer.print_z >= region_options.bottom_shell_thickness.0 - EPSILON;
                let dispatch = match (resolved.object.wall_generator, spiral_mode) {
                    (ProcessPerimeterGenerator::Arachne, false) => PerimeterDispatch::Arachne,
                    (ProcessPerimeterGenerator::Arachne, true)
                    | (ProcessPerimeterGenerator::Classic, _) => PerimeterDispatch::Classic,
                };
                PerimeterInputRecord {
                    source_object_index: plan.source_object_index,
                    transform_index: plan.transform_index,
                    planned_layer_index: layer_index,
                    layer_id: layer.id,
                    region_id,
                    compatible_region_ids: [region_id],
                    current: RegionLayerIndex {
                        region_index,
                        layer_index,
                    },
                    lower_layer_index: layer_index.checked_sub(1),
                    upper_layer_index,
                    upper_same_region: upper_layer_index.map(|layer_index| RegionLayerIndex {
                        region_index,
                        layer_index,
                    }),
                    lower_same_region,
                    layer_height: layer.height,
                    perimeter_flow: flow.perimeter_flow,
                    ext_perimeter_flow: flow.ext_perimeter_flow,
                    overhang_flow: flow.overhang_flow,
                    solid_infill_flow: flow.solid_infill_flow,
                    spiral_mode,
                    model_rotation_rad,
                    dispatch,
                }
            }));
        }
    }
    Ok(records)
}
