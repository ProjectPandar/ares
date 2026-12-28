//! `LayerTools::extruder` and `GCode.cpp:5074–5095` mixed wall splitting.

use crate::project_slice::gcode_emit::tool_ordering::{LayerTools, wiping::CollectionId};
use std::{cell::LazyCell, collections::BTreeMap};

use crate::project_slice::{
    extrusion_islands::{IslandLookup, fill_collection_usage, fill_role, gap_role, is_inner_wall},
    island_print_order::{IslandPrintEntity, OrderedExtrusionIsland, OrderedExtrusionLayer},
    perimeters::classic::entity_collections::ExtrusionEntityCollection,
};
use crate::{ExtrusionRole, RegionOptions, geometry::ExPolygon};

pub(super) fn split<'a>(
    layer: &mut OrderedExtrusionLayer,
    layer_tools: &LayerTools,
    slices: &[ExPolygon],
    region_options: impl Fn(usize) -> &'a RegionOptions,
    override_tool: impl Fn(CollectionId) -> Option<usize>,
) -> BTreeMap<(usize, bool), OrderedExtrusionLayer> {
    let count = layer.islands.len();
    let mut buckets = BTreeMap::new();
    // `LayerTools::extruder` selects the override before membership fallback.
    let tools = &layer_tools.extruders;
    let select_tool = |id: i32| {
        let tool = layer_tools.extruder(id);
        if tools.contains(&tool)
            || layer_tools
                .mixed_sublayers
                .iter()
                .any(|group| group.slot == tool)
        {
            tool
        } else {
            *tools.last().unwrap()
        }
    };
    let collection_usage = collection_usages(layer);
    let mut walls = Vec::new();
    for (island_id, island) in layer.islands.iter_mut().enumerate() {
        let mut wall_regions = std::mem::take(&mut island.perimeter_regions).into_iter();
        let mut fills = std::mem::take(&mut island.infill_regions)
            .into_iter()
            .zip(std::mem::take(&mut island.infill_collections));
        for entity in std::mem::take(&mut island.entities) {
            if let IslandPrintEntity::Perimeter(wall) = entity {
                let region = wall_regions
                    .next()
                    .expect("perimeter retains canonical region");
                walls.push((island_id, region, wall));
                continue;
            }
            let (region, collection) = fills.next().expect("fill retains canonical owner");
            let bucket = override_tool(CollectionId::Infill(collection)).map_or_else(
                || {
                    let (role, infill, solid) = collection_usage
                        .get(&(region, collection))
                        .copied()
                        .expect("every fill entity has a source collection usage");
                    let id = filament(role, infill, solid, region_options(region));
                    (select_tool(id), false)
                },
                |tool| (tool, true),
            );
            append(
                &mut buckets,
                bucket,
                (count, island_id, region, collection),
                entity,
            );
        }
    }
    // `GCode.cpp:7212-7248` looks each half of a split collection up by its own
    // first point without flush overrides, so a region's walls are placed in
    // layer order.
    walls.sort_by_key(|(_, _, wall)| wall.source_order);
    let lookup = LazyCell::new(|| IslandLookup::new(slices));
    for (island_id, region, wall) in walls {
        let collection = wall.source_order;
        let mut place = |island_id, wall, bucket| {
            append(
                &mut buckets,
                bucket,
                (count, island_id, region, collection),
                IslandPrintEntity::Perimeter(wall),
            );
        };
        match split_walls(wall, region_options(region)) {
            SplitWalls::Whole(wall, id) => {
                let bucket = override_tool(CollectionId::Perimeter(collection))
                    .map_or_else(|| (select_tool(id), false), |tool| (tool, true));
                place(island_id, wall, bucket);
            }
            SplitWalls::Halves(halves) => {
                for (half, id) in halves {
                    place(lookup.wall_island(&half), half, (select_tool(id), false));
                }
            }
        }
    }
    buckets
}

/// The collection with its filament, or its outer and inner halves
/// (`GCode.cpp:7228-7245`).
fn split_walls(collection: ExtrusionEntityCollection, options: &RegionOptions) -> SplitWalls {
    let inner_count = collection
        .entities
        .iter()
        .filter(|entity| is_inner_wall(entity))
        .count();
    let (outer_id, inner_id) = (
        options.outer_wall_filament_id.0,
        options.inner_wall_filament_id.0,
    );
    if outer_id == inner_id || inner_count == 0 || inner_count == collection.entities.len() {
        let id = if inner_count > 0 { inner_id } else { outer_id };
        return SplitWalls::Whole(collection, id);
    }
    let source_order = collection.source_order;
    let (inner, outer) = collection.entities.into_iter().partition(is_inner_wall);
    SplitWalls::Halves(
        [(outer, outer_id), (inner, inner_id)].map(|(entities, id)| {
            (
                ExtrusionEntityCollection {
                    entities,
                    source_order,
                },
                id,
            )
        }),
    )
}

enum SplitWalls {
    Whole(ExtrusionEntityCollection, i32),
    Halves([(ExtrusionEntityCollection, i32); 2]),
}

pub(super) fn append<K: Ord>(
    buckets: &mut BTreeMap<K, OrderedExtrusionLayer>,
    tool: K,
    position: (usize, usize, usize, usize),
    entity: IslandPrintEntity,
) {
    let (count, island, region, collection) = position;
    let target = buckets
        .entry(tool)
        .or_insert_with(|| OrderedExtrusionLayer {
            tool_regions: Vec::new(),
            islands: (0..count)
                .map(|_| OrderedExtrusionIsland {
                    entities: Vec::new(),
                    infill_regions: Vec::new(),
                    infill_collections: Vec::new(),
                    perimeter_regions: Vec::new(),
                })
                .collect(),
        });
    let target = &mut target.islands[island];
    if matches!(entity, IslandPrintEntity::Perimeter(_)) {
        target.perimeter_regions.push(region);
    } else {
        target.infill_regions.push(region);
        target.infill_collections.push(collection);
    }
    target.entities.push(entity);
}

fn filament(role: ExtrusionRole, infill: bool, solid: bool, options: &RegionOptions) -> i32 {
    if infill {
        if !solid {
            options.sparse_infill_filament_id.0
        } else if matches!(role, ExtrusionRole::TopSolidInfill | ExtrusionRole::Ironing) {
            options.top_surface_filament_id.0
        } else if role == ExtrusionRole::BottomSurface {
            options.bottom_surface_filament_id.0
        } else {
            options.internal_solid_filament_id.0
        }
    } else if role == ExtrusionRole::Perimeter {
        options.inner_wall_filament_id.0
    } else {
        options.outer_wall_filament_id.0
    }
}

type CollectionUsage = (ExtrusionRole, bool, bool);

/// `region_filament` (`ToolOrdering.cpp:144-158`): a fill collection chooses
/// one filament, and gap fills take the filament of the surface they fill.
fn collection_usages(layer: &OrderedExtrusionLayer) -> BTreeMap<(usize, usize), CollectionUsage> {
    let mut usages = BTreeMap::new();
    for island in &layer.islands {
        let mut fills = island.infill_regions.iter().zip(&island.infill_collections);
        for entity in &island.entities {
            if matches!(entity, IslandPrintEntity::Perimeter(_)) {
                continue;
            }
            let (&region, &collection) = fills.next().expect("fill retains canonical owner");
            match entity {
                IslandPrintEntity::FillCollection(collection_entity) => {
                    let usage = fill_collection_usage(collection_entity);
                    usages.insert(
                        (region, collection),
                        (usage.role, usage.has_infill, usage.has_solid_infill),
                    );
                }
                IslandPrintEntity::Fill(entity) => {
                    record_role(&mut usages, (region, collection), fill_role(entity));
                }
                IslandPrintEntity::Thin { simplified, .. } => {
                    record_role(&mut usages, (region, collection), gap_role(simplified));
                }
                IslandPrintEntity::Perimeter(_) => {
                    unreachable!("wall dispatch uses collection roles")
                }
            }
        }
    }
    usages
}

fn record_role(
    usages: &mut BTreeMap<(usize, usize), CollectionUsage>,
    key: (usize, usize),
    next: ExtrusionRole,
) {
    let usage = usages
        .entry(key)
        .or_insert((ExtrusionRole::None, false, false));
    usage.1 |= next.is_infill();
    usage.2 |= next.is_solid_infill();
    let role = usage.0;
    usage.0 = match (role, next) {
        (_, ExtrusionRole::GapFill) => role,
        (ExtrusionRole::None, _) => next,
        (current, other) if current == other => current,
        _ => ExtrusionRole::Mixed,
    };
}
