//! Original collection/copy views for `ToolOrdering.cpp:1585–1755`.
use super::super::LayerTools;
use super::{Collection, CollectionId, Object, Region};
use crate::project_slice::{
    extrusion_islands::PreparedPostExtrusionIslands,
    layers::PlannedLayer,
    perimeters::classic::traversal::PreparedPostClassicTraversal,
    support_material::{InstalledSupportLayer, SupportExtrusionEntity, SupportExtrusionPath},
};
use crate::{ExtrusionRole, RegionOptions, geometry::CoordinateScale};

pub(in crate::project_slice::gcode_emit::tool_ordering) fn object_layer_index(
    layers: &[PlannedLayer],
    print_z: f64,
) -> Option<usize> {
    // PrintObject.cpp:5537–5542: lower bound and inclusive upper bound.
    let index = layers.partition_point(|layer| layer.print_z < print_z - 1e-4);
    (layers.get(index)?.print_z <= print_z + 1e-4).then_some(index)
}

pub(in crate::project_slice::gcode_emit) fn objects(
    traversal: &PreparedPostClassicTraversal,
    original: &PreparedPostExtrusionIslands,
    support: &[Vec<InstalledSupportLayer>],
    layer_tools: &LayerTools,
) -> Vec<Object> {
    let print_z = layer_tools.print_z;
    traversal
        .objects
        .iter()
        .enumerate()
        .filter_map(|(id, prepared)| {
            let prelude = &prepared
                .predecessor
                .predecessor
                .predecessor
                .predecessor
                .object;
            let (source, transform) = prelude.identity();
            let resolved = traversal
                .resolved
                .objects
                .iter()
                .find(|object| object.source_object_index == source)
                .expect("print object retains resolved owner");
            let options = &resolved.object;
            if !options.flush_into_objects.0
                && !options.flush_into_infill.0
                && !options.flush_into_support.0
            {
                return None;
            }
            let regions = prelude.as_parts().0.as_parts().0.as_parts().2;
            let retained = &original.objects[id];
            let layer_index =
                object_layer_index(&prepared.physical_layers()[..retained.len()], print_z);
            let regions = layer_index.map(|index| {
                let collections = &retained[index].wiping_volumes;
                let mut output = regions
                    .iter()
                    .map(|input| {
                        let config = &input.options;
                        Region {
                            infill_first: config.is_infill_first.0,
                            wall_tool: layer_tool(layer_tools, config.outer_wall_filament_id.0),
                            sparse_tool: layer_tool(
                                layer_tools,
                                config.sparse_infill_filament_id.0,
                            ),
                            infills: Vec::new(),
                            perimeters: Vec::new(),
                        }
                    })
                    .collect::<Vec<_>>();
                for entry in &collections.infills {
                    let slot_tool = tool_slot(
                        layer_tools,
                        entry.surface_role,
                        entry.infill,
                        entry.solid,
                        &regions[entry.region].options,
                    );
                    output[entry.region].infills.push(Collection {
                        id: CollectionId::Infill(entry.id),
                        slot_tool,
                        tool: resolve_mixed(layer_tools, slot_tool),
                        role: entry.role,
                        volume: entry.volume,
                    });
                }
                for entry in &collections.perimeters {
                    let slot_tool = tool_slot(
                        layer_tools,
                        entry.role,
                        entry.infill,
                        entry.solid,
                        &regions[entry.region].options,
                    );
                    output[entry.region].perimeters.push(Collection {
                        id: CollectionId::Perimeter(entry.id),
                        slot_tool,
                        tool: resolve_mixed(layer_tools, slot_tool),
                        role: entry.role,
                        volume: entry.volume,
                    });
                }
                output
            });
            let support = &support[id];
            let index = support.partition_point(|layer| layer.print_z < print_z - 1e-4);
            let support = support
                .get(index)
                .filter(|_| options.flush_into_support.0)
                .filter(|layer| (layer.print_z - print_z).abs() < 1e-4)
                .map(|layer| {
                    layer
                        .support_fills
                        .iter()
                        .map(|entity| (entity.role(), support_volume(entity, traversal.scale)))
                        .collect()
                });
            Some(Object {
                id,
                copies: resolved.print_objects[transform].instance_indices.len(),
                flush_objects: options.flush_into_objects.0,
                flush_infill: options.flush_into_infill.0,
                flush_support: options.flush_into_support.0,
                support_tools: [
                    options.support_filament.0 as usize,
                    options.support_interface_filament.0 as usize,
                ],
                support_interface_not_for_body: options.support_interface_not_for_body.0,
                regions,
                support,
            })
        })
        .collect()
}

fn layer_slot(layer_tools: &LayerTools, filament: i32) -> usize {
    layer_tools
        .extruder_override
        .unwrap_or_else(|| (filament.max(1) - 1) as usize)
}

fn resolve_mixed(layer_tools: &LayerTools, slot: usize) -> usize {
    layer_tools
        .mixed_resolution
        .iter()
        .find_map(|&(virtual_id, physical)| (virtual_id == slot).then_some(physical))
        .unwrap_or(slot)
}

fn layer_tool(layer_tools: &LayerTools, filament: i32) -> usize {
    resolve_mixed(layer_tools, layer_slot(layer_tools, filament))
}

fn tool_slot(
    layer_tools: &LayerTools,
    role: ExtrusionRole,
    infill: bool,
    solid: bool,
    region: &RegionOptions,
) -> usize {
    let id = if infill {
        if !solid {
            region.sparse_infill_filament_id.0
        } else if matches!(role, ExtrusionRole::TopSolidInfill | ExtrusionRole::Ironing) {
            region.top_surface_filament_id.0
        } else if role == ExtrusionRole::BottomSurface {
            region.bottom_surface_filament_id.0
        } else {
            region.internal_solid_filament_id.0
        }
    } else if role == ExtrusionRole::Perimeter {
        region.inner_wall_filament_id.0
    } else {
        region.outer_wall_filament_id.0
    };
    layer_slot(layer_tools, id)
}

fn support_volume(entity: &SupportExtrusionEntity, scale: CoordinateScale) -> f64 {
    match entity {
        SupportExtrusionEntity::Path(path) | SupportExtrusionEntity::Loop(path) => {
            support_path_volume(path, scale)
        }
        SupportExtrusionEntity::MultiPath(paths) => paths
            .iter()
            .map(|path| support_path_volume(path, scale))
            .sum(),
        SupportExtrusionEntity::NoSort(entities) => entities
            .iter()
            .map(|entity| support_volume(entity, scale))
            .sum(),
    }
}

fn support_path_volume(path: &SupportExtrusionPath, scale: CoordinateScale) -> f64 {
    let length: f64 = path
        .polyline
        .points
        .windows(2)
        .map(|pair| {
            let dx = (pair[1].x - pair[0].x) as f64;
            let dy = (pair[1].y - pair[0].y) as f64;
            let dz = (pair[1].z - pair[0].z) as f64;
            (dx * dx + dy * dy + dz * dz).sqrt()
        })
        .sum();
    path.mm3_per_mm * (length * scale.factor())
}
