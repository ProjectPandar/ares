use std::collections::{BTreeMap, btree_map::Entry};

use crate::project_slice::{
    fill_entities::{FillExtrusionCollection, FillExtrusionEntity},
    island_print_order::{IslandPrintEntity, OrderedExtrusionIsland, OrderedExtrusionLayer},
    perimeters::classic::{
        entity_collections::ExtrusionEntityCollection, gap_extrusion::GapFillEntity,
    },
};

use super::super::model::SliceDataEntity;
use super::convert::{extrusion_collection, fill_entity, gap_collection};

pub(super) struct RegionEntities {
    pub(super) perimeters: SliceDataEntity,
    pub(super) fills: SliceDataEntity,
    pub(super) thin_fills: SliceDataEntity,
}

enum FillGroup<'a> {
    Collection(&'a FillExtrusionCollection),
    Expanded(Vec<&'a FillExtrusionEntity>),
    Thin(&'a GapFillEntity),
}

pub(super) fn collect(
    layer: Option<&OrderedExtrusionLayer>,
    region_count: usize,
) -> Vec<RegionEntities> {
    let mut perimeters: Vec<BTreeMap<usize, &ExtrusionEntityCollection>> =
        (0..region_count).map(|_| BTreeMap::new()).collect();
    let mut fills: Vec<BTreeMap<usize, FillGroup<'_>>> =
        (0..region_count).map(|_| BTreeMap::new()).collect();
    let mut thin_fills: Vec<BTreeMap<usize, &GapFillEntity>> =
        (0..region_count).map(|_| BTreeMap::new()).collect();

    if let Some(layer) = layer {
        collect_layer(layer, &mut perimeters, &mut fills, &mut thin_fills);
    }

    (0..region_count)
        .map(|region| {
            let perimeter_entities = perimeters[region]
                .values()
                .map(|collection| extrusion_collection(collection))
                .collect();
            let fill_entities = fills[region]
                .values()
                .map(|group| match group {
                    FillGroup::Collection(collection) => SliceDataEntity::Collection {
                        no_sort: collection.no_sort,
                        entities: collection.entities.iter().map(fill_entity).collect(),
                    },
                    FillGroup::Expanded(values) => SliceDataEntity::Collection {
                        no_sort: false,
                        entities: values.iter().map(|value| fill_entity(value)).collect(),
                    },
                    FillGroup::Thin(value) => SliceDataEntity::Collection {
                        no_sort: false,
                        entities: vec![gap_collection(value)],
                    },
                })
                .collect();
            let thin_entities = thin_fills[region]
                .values()
                .map(|value| gap_collection(value))
                .collect();
            RegionEntities {
                perimeters: SliceDataEntity::Collection {
                    no_sort: false,
                    entities: perimeter_entities,
                },
                fills: SliceDataEntity::Collection {
                    no_sort: false,
                    entities: fill_entities,
                },
                thin_fills: SliceDataEntity::Collection {
                    no_sort: false,
                    entities: thin_entities,
                },
            }
        })
        .collect()
}

fn collect_layer<'a>(
    layer: &'a OrderedExtrusionLayer,
    perimeters: &mut [BTreeMap<usize, &'a ExtrusionEntityCollection>],
    fills: &mut [BTreeMap<usize, FillGroup<'a>>],
    thin_fills: &mut [BTreeMap<usize, &'a GapFillEntity>],
) {
    for island in &layer.islands {
        collect_island(island, perimeters, fills, thin_fills);
    }
}

fn collect_island<'a>(
    island: &'a OrderedExtrusionIsland,
    perimeters: &mut [BTreeMap<usize, &'a ExtrusionEntityCollection>],
    fills: &mut [BTreeMap<usize, FillGroup<'a>>],
    thin_fills: &mut [BTreeMap<usize, &'a GapFillEntity>],
) {
    let mut perimeter_index = 0;
    let mut infill_index = 0;
    for entity in &island.entities {
        match entity {
            IslandPrintEntity::Perimeter(collection) => {
                let region = island.perimeter_regions[perimeter_index];
                perimeter_index += 1;
                insert_perimeter(perimeters, region, collection);
            }
            IslandPrintEntity::Fill(fill) => {
                let region = island.infill_regions[infill_index];
                let source = island.infill_collections[infill_index];
                infill_index += 1;
                insert_fill(fills, region, source, fill);
            }
            IslandPrintEntity::FillCollection(collection) => {
                let region = island.infill_regions[infill_index];
                let source = island.infill_collections[infill_index];
                infill_index += 1;
                insert_fill_collection(fills, region, source, collection);
            }
            IslandPrintEntity::Thin(thin) => {
                let region = island.infill_regions[infill_index];
                let source = island.infill_collections[infill_index];
                infill_index += 1;
                insert_thin(
                    fills,
                    thin_fills,
                    (region, source),
                    (&thin.current, &thin.original),
                );
            }
        }
    }
}

fn insert_perimeter<'a>(
    perimeters: &mut [BTreeMap<usize, &'a ExtrusionEntityCollection>],
    region: usize,
    collection: &'a ExtrusionEntityCollection,
) {
    if let Some(region_perimeters) = perimeters.get_mut(region) {
        region_perimeters.insert(collection.source_order, collection);
    }
}

fn insert_fill<'a>(
    fills: &mut [BTreeMap<usize, FillGroup<'a>>],
    region: usize,
    source: usize,
    fill: &'a FillExtrusionEntity,
) {
    let Some(region_fills) = fills.get_mut(region) else {
        return;
    };
    match region_fills.entry(source) {
        Entry::Vacant(entry) => {
            entry.insert(FillGroup::Expanded(vec![fill]));
        }
        Entry::Occupied(mut entry) => {
            if let FillGroup::Expanded(values) = entry.get_mut() {
                values.push(fill);
            }
        }
    }
}

fn insert_fill_collection<'a>(
    fills: &mut [BTreeMap<usize, FillGroup<'a>>],
    region: usize,
    source: usize,
    collection: &'a FillExtrusionCollection,
) {
    if let Some(region_fills) = fills.get_mut(region) {
        region_fills.insert(source, FillGroup::Collection(collection));
    }
}

fn insert_thin<'a>(
    fills: &mut [BTreeMap<usize, FillGroup<'a>>],
    thin_fills: &mut [BTreeMap<usize, &'a GapFillEntity>],
    (region, source): (usize, usize),
    (fill, thin): (&'a GapFillEntity, &'a GapFillEntity),
) {
    if let Some(region_thin) = thin_fills.get_mut(region) {
        region_thin.insert(source, thin);
    }
    if let Some(region_fills) = fills.get_mut(region) {
        region_fills.insert(source, FillGroup::Thin(fill));
    }
}
