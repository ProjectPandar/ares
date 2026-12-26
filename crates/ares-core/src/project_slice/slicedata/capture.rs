mod convert;
mod entities;

use crate::{
    ExtrusionRole, SliceError,
    geometry::{CoordinateScale, ExPolygon, FillRule, union_ex},
    project_slice::{
        island_print_order::PreparedPostIslandPrintOrder,
        perimeters::{classic::materialize::Polyline3, flow::ordinary_volume},
        raft::{
            RaftLayerKind, RaftLayerPlan,
            bridge::build_project_raft,
            fills::{RaftEntity, raft_layer_entities},
        },
        support_material::{InstalledSupportLayer, SupportExtrusionEntity, SupportExtrusionPath},
    },
};

use super::{
    config_hash::region_config_hash,
    model::{
        SliceDataFirstLayerGroup, SliceDataLayer, SliceDataLayerRegion, SliceDataObject,
        SliceDataSupportLayer,
    },
};
use convert::{expolygon, expolygon_bbox, expolygons_bbox, support_fills, surface};
use entities::collect as collect_entities;

const LOGICAL_EPSILON: f64 = 1e-4;

pub(in crate::project_slice) fn capture(
    ordered: &PreparedPostIslandPrintOrder,
) -> Result<Vec<SliceDataObject>, SliceError> {
    let traversal = &ordered
        .predecessor
        .predecessor
        .predecessor
        .predecessor
        .predecessor
        .predecessor
        .predecessor;
    let horizontal = &ordered
        .predecessor
        .predecessor
        .predecessor
        .predecessor
        .predecessor
        .predecessor;
    let process = &traversal.resolved.views.full.process;
    let layout = crate::project_slice::shared::SharedLayout::new(&traversal.resolved.objects, true);
    let skips_shared =
        |index: usize| traversal.objects.len() == layout.full_len() && !layout.keeps_full(index);
    let mut support_layers = ordered.support_layers.clone();
    for object_index in 0..traversal.objects.len() {
        if skips_shared(object_index) {
            continue;
        }
        if support_layers
            .get(object_index)
            .is_some_and(|layers| !layers.is_empty())
        {
            continue;
        }
        let source_index = traversal.objects[object_index]
            .predecessor
            .predecessor
            .predecessor
            .predecessor
            .object
            .identity()
            .0;
        let Some(resolved) = traversal
            .resolved
            .objects
            .iter()
            .find(|resolved| resolved.source_object_index == source_index)
        else {
            continue;
        };
        let object = &resolved.object;
        if object.raft_layers.0 <= 0 {
            continue;
        }
        let parameters = traversal.objects[object_index].slicing_parameters();
        let first_layer = traversal.objects[object_index].slices(0).unwrap_or(&[]);
        let Some(mut stream) = build_project_raft(
            (
                &traversal.resolved.views.full,
                traversal
                    .resolved
                    .nozzle_diameters(&traversal.resolved.applied_filament_map),
            ),
            object,
            parameters,
            first_layer,
            traversal.scale,
        )?
        else {
            continue;
        };
        if let Some(exclusion) =
            crate::project_slice::support_material::exclusion_volumes::SupportExclusionContext::new(
                traversal,
                object_index,
                0.0,
            )?
        {
            exclusion.trim_raft_plans(object, &mut stream.plans)?;
        }
        let total_raft_layers = parameters.base_raft_layers + parameters.interface_raft_layers;
        let n_raft_layers = stream.plans.len().min(total_raft_layers.saturating_sub(1));
        let mut layers = Vec::with_capacity(stream.plans.len());
        let mut interface_cursor = 0usize;
        for (index, plan) in stream.plans.iter().enumerate() {
            if plan.polygons.is_empty() {
                continue;
            }
            let interface_id = match plan.z.kind {
                RaftLayerKind::Base => interface_cursor,
                RaftLayerKind::Interface => {
                    let id = interface_cursor;
                    interface_cursor += 1;
                    id
                }
                RaftLayerKind::Contact => layers
                    .iter()
                    .find(|layer: &&InstalledSupportLayer| {
                        (layer.print_z - plan.z.bottom_z).abs() < LOGICAL_EPSILON
                    })
                    .map_or(interface_cursor, |layer| layer.interface_id + 1),
            };
            let support_islands = raft_support_islands(plan, index, n_raft_layers)?;
            let support_fills = raft_support_fills(plan, traversal.scale)?;
            layers.push(InstalledSupportLayer {
                id: layers.len(),
                inner_tree: false,
                interface_id,
                print_z: plan.z.print_z,
                height: plan.height_mm,
                slice_z: -1.0,
                slices: Vec::new(),
                support_islands,
                tree_base_areas: None,
                support_fills,
            });
        }
        if support_layers.len() <= object_index {
            support_layers.resize_with(object_index + 1, Vec::new);
        }
        support_layers[object_index] = layers;
    }
    crate::project_slice::path_simplification::simplify_support_layers(
        &mut support_layers,
        traversal.scale,
        process.print.resolution.0,
        process.gcode.enable_arc_fitting == crate::ArcFittingMode::Enabled
            && !process.print.spiral_mode.0,
    );
    let mut objects = Vec::with_capacity(traversal.objects.len());
    for object_index in 0..traversal.objects.len() {
        if skips_shared(object_index) {
            continue;
        }
        let prelude = &traversal.objects[object_index]
            .predecessor
            .predecessor
            .predecessor
            .predecessor
            .object;
        let (compensated, _) = prelude.as_parts();
        let (post_regions, lslices) = compensated.as_parts();
        let (plan, _, regions) = post_regions.as_parts();
        let project_object = &traversal.project.objects()[plan.source_object_index];
        let (_, print_object) = traversal.print_object_config(object_index);
        let instance_index = print_object.instance_indices.first().copied().unwrap_or(0);
        let instance = &project_object.instances()[instance_index];
        let identify_id = instance
            .loaded_label_id()
            .filter(|&id| id > 0)
            .map(u64::from)
            .unwrap_or_else(|| u64::from(instance.labeled_id()));
        let overhangs =
            crate::project_slice::gcode_emit::motion::overhang_expolygons(traversal, object_index)?;
        let groups = crate::project_slice::gcode_emit::first_layer_groups(traversal, object_index)?;
        let records = &horizontal.objects[object_index].records;
        let layer_count = plan.layers.len();
        let mut layers = Vec::with_capacity(layer_count);
        for (layer_index, layer) in plan.layers.iter().enumerate() {
            let layer_entities = ordered
                .objects
                .get(object_index)
                .and_then(|layers| layers.get(layer_index));
            let region_entities = collect_entities(layer_entities, regions.len());
            let layer_regions = regions
                .iter()
                .enumerate()
                .map(|(region_index, region)| {
                    let (_, options, _) = region.as_parts();
                    let record = records
                        .get(region_index * layer_count + layer_index)
                        .and_then(Option::as_ref);
                    let slices = record
                        .map_or(&[][..], |record| record.slices.as_slice())
                        .iter()
                        .map(surface)
                        .collect();
                    let fill_surfaces = record
                        .map_or(&[][..], |record| record.fill_surfaces.as_slice())
                        .iter()
                        .map(surface)
                        .collect();
                    let fill_expolygons = record
                        .map_or(&[][..], |record| record.fill_expolygons.as_slice())
                        .iter()
                        .map(expolygon)
                        .collect();
                    let fill_no_overlap = record
                        .map(|record| record.fill_no_overlap_expolygons.as_slice())
                        .unwrap_or_default();
                    let fill_no_overlap_expolygons =
                        fill_no_overlap.iter().map(expolygon).collect();
                    let raw_slices = prelude
                        .raw_slices(region_index, layer_index)
                        .iter()
                        .map(expolygon)
                        .collect();
                    let entities = &region_entities[region_index];
                    SliceDataLayerRegion {
                        config_hash: region_config_hash(options),
                        slices,
                        raw_slices,
                        thin_fills: entities.thin_fills.clone(),
                        fill_expolygons,
                        fill_surfaces,
                        fill_no_overlap_expolygons,
                        unsupported_bridge_edges: Vec::new(),
                        perimeters: entities.perimeters.clone(),
                        fills: entities.fills.clone(),
                    }
                })
                .collect();
            let sliced_polygons = lslices.get(layer_index).map_or(&[][..], Vec::as_slice);
            let layer_overhangs = overhangs.get(layer_index).map_or(&[][..], Vec::as_slice);
            layers.push(SliceDataLayer {
                print_z: layer.print_z,
                height: layer.height,
                slice_z: layer.slice_z,
                layer_id: layer.id,
                sliced_polygons: sliced_polygons.iter().map(expolygon).collect(),
                sliced_bboxes: sliced_polygons.iter().map(expolygon_bbox).collect(),
                overhang_polygons: layer_overhangs.iter().map(expolygon).collect(),
                overhang_bbox: expolygons_bbox(layer_overhangs),
                layer_regions,
            });
        }
        let first_layer_groups = groups
            .into_iter()
            .map(|(group_id, volume_ids, slices)| SliceDataFirstLayerGroup {
                group_id,
                volume_ids,
                slices: slices.iter().map(expolygon).collect(),
            })
            .collect();
        let support_layers = support_layers
            .get(object_index)
            .map_or(&[][..], Vec::as_slice)
            .iter()
            .map(|layer| SliceDataSupportLayer {
                layer: SliceDataLayer {
                    print_z: layer.print_z,
                    height: layer.height,
                    slice_z: layer.slice_z,
                    layer_id: layer.id,
                    sliced_polygons: layer.slices.iter().map(expolygon).collect(),
                    sliced_bboxes: layer.slices.iter().map(expolygon_bbox).collect(),
                    overhang_polygons: Vec::new(),
                    overhang_bbox: expolygons_bbox(&[]),
                    layer_regions: Vec::new(),
                },
                interface_id: layer.interface_id,
                support_type: if layer.inner_tree { 1 } else { 0 },
                support_islands: layer.support_islands.iter().map(expolygon).collect(),
                support_fills: support_fills(&layer.support_fills),
            })
            .collect();
        objects.push(SliceDataObject {
            name: project_object.name().to_owned(),
            identify_id,
            layers,
            support_layers,
            first_layer_groups,
        });
    }
    Ok(objects)
}

fn raft_support_islands(
    plan: &RaftLayerPlan,
    index: usize,
    n_raft_layers: usize,
) -> Result<Vec<ExPolygon>, SliceError> {
    if index < n_raft_layers {
        return Ok(Vec::new());
    }
    union_ex(&plan.polygons, FillRule::NonZero)
        .map_err(|error| SliceError::InvalidInput(format!("support raft islands: {error:?}")))
}

fn raft_support_fills(
    plan: &RaftLayerPlan,
    scale: CoordinateScale,
) -> Result<Vec<SupportExtrusionEntity>, SliceError> {
    let role = if plan.z.kind == RaftLayerKind::Base {
        ExtrusionRole::SupportMaterial
    } else {
        ExtrusionRole::SupportMaterialInterface
    };
    let width = plan.width_mm as f32;
    let height = plan.height_mm as f32;
    let mm3_per_mm = ordinary_volume(width, height);
    let raw = raft_layer_entities(&plan.polygons, plan.spec, scale)
        .map_err(|error| SliceError::InvalidInput(format!("support raft capture: {error:?}")))?;
    let mut fills = Vec::with_capacity(raw.len());
    for entity in raw {
        let fill = match entity {
            RaftEntity::Path(line) => SupportExtrusionEntity::Path(raft_support_path(
                line,
                role,
                (mm3_per_mm, width, height),
                true,
            )),
            RaftEntity::Oriented(line) => SupportExtrusionEntity::Path(raft_support_path(
                line,
                role,
                (mm3_per_mm, width, height),
                false,
            )),
            RaftEntity::NoSort(lines) => SupportExtrusionEntity::NoSort(
                lines
                    .into_iter()
                    .map(|line| {
                        SupportExtrusionEntity::Path(raft_support_path(
                            line,
                            role,
                            (mm3_per_mm, width, height),
                            true,
                        ))
                    })
                    .collect(),
            ),
        };
        fills.push(fill);
    }
    Ok(fills)
}

fn raft_support_path(
    line: crate::geometry::Polyline,
    role: ExtrusionRole,
    parameters: (f64, f32, f32),
    can_reverse: bool,
) -> SupportExtrusionPath {
    SupportExtrusionPath::from_loaded(
        Polyline3::from_xy(line, Vec::new()),
        role,
        parameters,
        can_reverse,
    )
}
