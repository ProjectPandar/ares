use std::collections::{BTreeMap, BTreeSet};

use super::object::append;
use crate::project::region_graph::gradient::roles;
use crate::project_slice::{
    gcode_emit::tool_ordering::mixed::{MixedSublayerGroup, Sublayer},
    island_print_order::{IslandPrintEntity, OrderedExtrusionLayer},
    region_slices::PostRegion,
};

#[derive(Clone)]
pub(in crate::project_slice::gcode_emit::layers) struct Pass {
    pub(in crate::project_slice::gcode_emit::layers) sublayer: Sublayer,
    pub(in crate::project_slice::gcode_emit::layers) body: OrderedExtrusionLayer,
}

// GCode.cpp:7947–8046: split the logical slot's buckets, preserving their island indices.
pub(in crate::project_slice::gcode_emit::layers) fn split(
    layer: &mut OrderedExtrusionLayer,
    group: &MixedSublayerGroup,
    (object, component): (usize, usize),
    regions: &[PostRegion],
) -> Option<Vec<Pass>> {
    let mut samples = group.volume_sublayers(object, component).peekable();
    samples.peek()?;
    let count = layer.islands.len();
    let present = layer
        .islands
        .iter()
        .flat_map(|island| {
            island
                .perimeter_regions
                .iter()
                .chain(&island.infill_regions)
        })
        .filter_map(|&id| {
            let region = &regions[id];
            roles(&region.options)
                .contains(&((group.slot + 1) as i32))
                .then_some(region.gradient_volume_id)
        })
        .collect::<BTreeSet<_>>();
    let mut buckets = BTreeMap::new();
    for (island_id, island) in layer.islands.iter_mut().enumerate() {
        let mut walls = std::mem::take(&mut island.perimeter_regions).into_iter();
        let mut fills = std::mem::take(&mut island.infill_regions)
            .into_iter()
            .zip(std::mem::take(&mut island.infill_collections));
        for entity in std::mem::take(&mut island.entities) {
            let (region, collection) = if let IslandPrintEntity::Perimeter(wall) = &entity {
                (
                    walls.next().expect("perimeter retains canonical region"),
                    wall.source_order,
                )
            } else {
                fills.next().expect("fill retains canonical owner")
            };
            append(
                &mut buckets,
                regions[region].gradient_volume_id,
                (count, island_id, region, collection),
                entity,
            );
        }
    }
    let mut passes = samples
        .filter(|(volume, _)| present.contains(&Some(*volume)))
        .filter_map(|(volume, sublayer)| {
            Some(Pass {
                sublayer: sublayer?,
                body: buckets.remove(&Some(volume))?,
            })
        })
        .collect::<Vec<_>>();
    if present.contains(&None)
        && let Some(body) = buckets.remove(&None)
    {
        passes.push(Pass {
            sublayer: group.sublayer(object, component),
            body,
        });
    }
    Some(passes)
}
