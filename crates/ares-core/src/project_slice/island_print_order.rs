pub(in crate::project_slice) mod visits;

use crate::{
    geometry::Point,
    project_slice::{
        extrusion_islands::{ExtrusionIsland, IslandInfillEntity, PreparedPostExtrusionIslands},
        fill_entities::{FillExtrusionCollection, FillExtrusionEntity},
        perimeters::classic::{
            entity_collections::ExtrusionEntityCollection, gap_extrusion::GapFillEntity,
            shortest_path::ChainEntity,
        },
    },
};

#[derive(Clone, Debug, PartialEq)]
pub(in crate::project_slice) struct ThinFill {
    pub(in crate::project_slice) current: GapFillEntity,
    pub(in crate::project_slice) original: GapFillEntity,
}

impl ThinFill {
    fn new(entity: GapFillEntity) -> Self {
        Self {
            original: entity.clone(),
            current: entity,
        }
    }
}

impl std::ops::Deref for ThinFill {
    type Target = GapFillEntity;

    fn deref(&self) -> &Self::Target {
        &self.current
    }
}

impl std::ops::DerefMut for ThinFill {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.current
    }
}

#[derive(Clone, Debug, PartialEq)]
pub(in crate::project_slice) enum IslandPrintEntity {
    Perimeter(ExtrusionEntityCollection),
    Fill(FillExtrusionEntity),
    FillCollection(FillExtrusionCollection),
    Thin(ThinFill),
}

#[derive(Clone, Debug, PartialEq)]
pub(in crate::project_slice) struct OrderedExtrusionIsland {
    pub(in crate::project_slice) entities: Vec<IslandPrintEntity>,
    pub(in crate::project_slice) infill_regions: Vec<usize>,
    pub(in crate::project_slice) infill_collections: Vec<usize>,
    pub(in crate::project_slice) perimeter_regions: Vec<usize>,
}

#[derive(Clone, Debug, PartialEq)]
pub(in crate::project_slice) struct OrderedExtrusionLayer {
    pub(in crate::project_slice) islands: Vec<OrderedExtrusionIsland>,
    pub(in crate::project_slice) tool_regions: Vec<super::extrusion_islands::RegionToolUsage>,
}

pub(in crate::project_slice) struct PreparedPostIslandPrintOrder {
    pub(in crate::project_slice) predecessor: PreparedPostExtrusionIslands,
    pub(in crate::project_slice) objects: Vec<Vec<OrderedExtrusionLayer>>,
    pub(in crate::project_slice) support_layers:
        Vec<Vec<super::support_material::InstalledSupportLayer>>,
    /// Top surfaces per object per layer — the classified kinds from the
    /// surface-type stage (`get_boundary`'s top subtraction,
    /// `AvoidCrossingPerimeters.cpp:1122-1132`).
    pub(in crate::project_slice) top_surfaces: Vec<Vec<Vec<crate::geometry::ExPolygon>>>,
    /// Per-object per-layer curled lines from the pre-emit estimation
    /// (`PrintObject::estimate_curled_extrusions`, `PrintObject.cpp:
    /// 897-913`) — the stored `Layer::curled_lines` consumed one layer
    /// later by the overhang estimator.
    pub(in crate::project_slice) curled_lines: Vec<Vec<Vec<super::gcode_emit::motion::CurledLine>>>,
    /// Per-object per-layer seam penalty data for the Nearest seam mode
    /// (`SeamPlacer.cpp:930-940` `pick_nearest_seam_point_index` —
    /// overhang, embedded distance, visibility + angle penalty per
    /// candidate, ready for the emit-time gaussian distance penalty).
    pub(in crate::project_slice) nearest_seam_plans: Vec<Vec<NearestSeamLayer>>,
}

impl PreparedPostIslandPrintOrder {
    /// The resolved filament config the emit pass printed with.
    pub(in crate::project_slice) fn filament(&self) -> &crate::FilamentGCodeSourceOptions {
        &self
            .predecessor
            .predecessor
            .predecessor
            .predecessor
            .predecessor
            .predecessor
            .predecessor
            .resolved
            .views
            .full
            .filament
            .gcode
    }

    pub(in crate::project_slice) fn plate_custom_gcodes(
        &self,
    ) -> Vec<crate::gcode_processor::CustomGCodeItem> {
        self.predecessor
            .predecessor
            .predecessor
            .predecessor
            .predecessor
            .predecessor
            .predecessor
            .project
            .curr_plate_custom_gcodes()
            .gcodes
    }
}

/// Per-layer candidate data for the Nearest seam selection at emit time
/// (`SeamPlacer.cpp:1500-1560` `place_seam` with spNearest — geometric
/// loop-to-perimeter match, then gaussian distance penalty minimization
/// per `pick_nearest_seam_point_index`).
pub(in crate::project_slice) struct NearestSeamLayer {
    /// Unscaled candidate positions `(x, y, z)` — upstream `SeamCandidate::
    /// position` is a `Vec3f` whose z is the layer `slice_z`
    /// (`SeamPlacer.cpp:1025,1509`); the KD tree partitions on all three
    /// axes (`KDTreeIndirect<3>`), so z must be stored even though it is
    /// constant within a layer.
    pub(in crate::project_slice) positions: Vec<(f32, f32, f32)>,
    /// Penalty score per candidate: `visibility +
    /// ANGLE_IMPORTANCE_NEAREST * angle_penalty` (`SeamPlacer.cpp:788-791`).
    pub(in crate::project_slice) scores: Vec<f32>,
    pub(in crate::project_slice) paint_states: Vec<super::seam_candidates::PaintState>,
    /// Overhang distance per candidate (`SeamPlacer.cpp:765-767`).
    pub(in crate::project_slice) overhangs: Vec<f32>,
    pub(in crate::project_slice) unsupported_distances: Option<Vec<f32>>,
    /// Embedded (hidden-inside) distance per candidate
    /// (`SeamCandidate::embedded_distance`, `SeamPlacer.cpp:769-775`).
    pub(in crate::project_slice) embedded: Vec<f32>,
    /// Perimeter point ranges `(start_index, end_index)` per perimeter
    /// (`SeamCandidate::perimeter`).
    pub(in crate::project_slice) perimeter_ranges: Vec<(usize, usize)>,
    /// Per-candidate perimeter index (candidate → perimeter).
    pub(in crate::project_slice) perimeter_of_candidate: Vec<usize>,
    /// Per-candidate local ccw angle in radians (`SeamCandidate::local_ccw_angle`).
    pub(in crate::project_slice) ccw_angles: Vec<f32>,
    /// The layer's candidate KD tree — built once and reused across
    /// perimeter loops like upstream `SeamPlacer` (`SeamPlacer.cpp:
    /// 1021-1036` builds one tree per layer).
    pub(in crate::project_slice) kdtree:
        std::cell::OnceCell<crate::project_slice::seam_placement::kdtree::KdTree>,
}

pub(in crate::project_slice) fn prepare(
    mut predecessor: PreparedPostExtrusionIslands,
    top_surfaces: Vec<Vec<Vec<crate::geometry::ExPolygon>>>,
) -> PreparedPostIslandPrintOrder {
    let nearest_seam_plans: Vec<Vec<NearestSeamLayer>> = Vec::new();
    let infill_first = {
        let traversal = &predecessor
            .predecessor
            .predecessor
            .predecessor
            .predecessor
            .predecessor
            .predecessor;
        (0..traversal.objects.len())
            .map(|index| {
                let config = traversal.print_object_config(index).0;
                config
                    .layer_candidates
                    .iter()
                    .flat_map(|candidate| &candidate.model_parts)
                    .next()
                    .map(|part| part.region.is_infill_first.0)
                    .or_else(|| {
                        config
                            .all_regions
                            .first()
                            .map(|region| region.is_infill_first.0)
                    })
                    .unwrap_or(false)
            })
            .collect::<Vec<_>>()
    };
    let objects = order_all_objects(&mut predecessor.objects, &infill_first);
    PreparedPostIslandPrintOrder {
        predecessor,
        objects,
        top_surfaces,
        curled_lines: Vec::new(),
        nearest_seam_plans,
        support_layers: Vec::new(),
    }
}

pub(in crate::project_slice) fn prepare_loaded_object(
    mut layers: Vec<super::extrusion_islands::LayerExtrusionIslands>,
    top_surfaces: Vec<Vec<crate::geometry::ExPolygon>>,
    infill_first: bool,
) -> (
    Vec<OrderedExtrusionLayer>,
    Vec<Vec<crate::geometry::ExPolygon>>,
) {
    let ordered = layers
        .iter_mut()
        .enumerate()
        .map(|(layer_index, layer)| order_layer(infill_first, layer_index, layer))
        .collect();
    (ordered, top_surfaces)
}

fn order_all_objects(
    objects: &mut [Vec<super::extrusion_islands::LayerExtrusionIslands>],
    infill_first: &[bool],
) -> Vec<Vec<OrderedExtrusionLayer>> {
    #[cfg(all(feature = "parallel", not(target_arch = "wasm32")))]
    if objects.iter().map(Vec::len).sum::<usize>() > 1 {
        use rayon::prelude::*;
        return objects
            .par_iter_mut()
            .enumerate()
            .map(|(object_index, layers)| order_object_parallel(layers, infill_first[object_index]))
            .collect();
    }
    objects
        .iter_mut()
        .enumerate()
        .map(|(object_index, layers)| {
            let infill_first_obj = infill_first[object_index];
            layers
                .iter_mut()
                .enumerate()
                .map(|(layer_index, layer)| order_layer(infill_first_obj, layer_index, layer))
                .collect()
        })
        .collect()
}

#[cfg(all(feature = "parallel", not(target_arch = "wasm32")))]
fn order_object_parallel(
    layers: &mut [super::extrusion_islands::LayerExtrusionIslands],
    infill_first_obj: bool,
) -> Vec<OrderedExtrusionLayer> {
    use rayon::prelude::*;
    layers
        .par_iter_mut()
        .enumerate()
        .map(|(layer_index, layer)| order_layer(infill_first_obj, layer_index, layer))
        .collect()
}

fn order_layer(
    infill_first_obj: bool,
    layer_index: usize,
    layer: &mut super::extrusion_islands::LayerExtrusionIslands,
) -> OrderedExtrusionLayer {
    OrderedExtrusionLayer {
        tool_regions: std::mem::take(&mut layer.tool_regions),
        islands: std::mem::take(&mut layer.islands)
            .into_iter()
            .map(|island| order_island(island, layer_index == 0, infill_first_obj))
            .collect(),
    }
}

pub(in crate::project_slice) fn order_island(
    island: ExtrusionIsland,
    first_layer: bool,
    infill_first: bool,
) -> OrderedExtrusionIsland {
    let ExtrusionIsland {
        infills,
        perimeters,
    } = island;
    let mut entities = Vec::with_capacity(perimeters.len() + infills.len());
    let mut perimeter_regions = Vec::with_capacity(perimeters.len());
    let mut infill_regions = Vec::with_capacity(infills.len());
    let mut infill_collections = Vec::with_capacity(infills.len());
    let map_infill = |entity| match entity {
        IslandInfillEntity::Fill(entity) => IslandPrintEntity::Fill(entity),
        IslandInfillEntity::FillCollection(collection) => {
            IslandPrintEntity::FillCollection(collection)
        }
        IslandInfillEntity::Thin(entity) => IslandPrintEntity::Thin(ThinFill::new(entity)),
    };
    if !first_layer && infill_first {
        for (region, collection, entity) in infills {
            infill_regions.push(region);
            infill_collections.push(collection);
            entities.push(map_infill(entity));
        }
        for (region, perimeter) in perimeters {
            perimeter_regions.push(region);
            entities.push(IslandPrintEntity::Perimeter(perimeter));
        }
    } else {
        for (region, perimeter) in perimeters {
            perimeter_regions.push(region);
            entities.push(IslandPrintEntity::Perimeter(perimeter));
        }
        for (region, collection, entity) in infills {
            infill_regions.push(region);
            infill_collections.push(collection);
            entities.push(map_infill(entity));
        }
    }
    OrderedExtrusionIsland {
        entities,
        infill_regions,
        infill_collections,
        perimeter_regions,
    }
}

impl ChainEntity for IslandPrintEntity {
    fn is_loop(&self) -> bool {
        match self {
            Self::Fill(entity) => entity.is_loop(),
            Self::Thin(entity) => entity.is_loop(),
            _ => false,
        }
    }

    fn first_point(&self) -> Point {
        match self {
            Self::Fill(entity) => entity.first_point(),
            Self::FillCollection(collection) => collection.first_point(),
            Self::Thin(entity) => entity.first_point(),
            Self::Perimeter(_) => unreachable!("only infill entities are chained"),
        }
    }

    fn last_point(&self) -> Point {
        match self {
            Self::Fill(entity) => entity.last_point(),
            Self::FillCollection(collection) => collection.last_point(),
            Self::Thin(entity) => entity.last_point(),
            Self::Perimeter(_) => unreachable!("only infill entities are chained"),
        }
    }

    fn can_reverse(&self) -> bool {
        match self {
            Self::Fill(entity) => entity.can_reverse(),
            Self::FillCollection(collection) => !collection.no_sort,
            Self::Thin(entity) => ChainEntity::can_reverse(&entity.current),
            Self::Perimeter(_) => unreachable!("only infill entities are chained"),
        }
    }

    fn reverse(&mut self) {
        match self {
            Self::Fill(entity) => entity.reverse(),
            Self::FillCollection(collection) => collection.reverse(),
            Self::Thin(entity) => entity.reverse(),
            Self::Perimeter(_) => unreachable!("only infill entities are chained"),
        }
    }
}

pub(in crate::project_slice) fn internal_surfaces(
    prepared: &PreparedPostExtrusionIslands,
    object_index: usize,
    layer_index: usize,
) -> Vec<&crate::project_slice::region_slices::RegionSurface> {
    let external_surfaces = &prepared.predecessor.predecessor.predecessor.predecessor;
    let horizontal = &external_surfaces.predecessor;
    let layer_count = horizontal.predecessor.objects[object_index]
        .physical_layers()
        .len();
    horizontal.objects[object_index]
        .records
        .chunks_exact(layer_count)
        .filter_map(|records| records[layer_index].as_ref())
        .flat_map(|record| &record.slices)
        .collect()
}
