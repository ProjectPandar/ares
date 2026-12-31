use crate::{
    CancelToken, ProcessSeamPosition, SliceError,
    geometry::CoordinateScale,
    project_slice::{
        island_print_order::{IslandPrintEntity, OrderedExtrusionLayer},
        perimeters::{
            classic::{
                entity_collections::{ExtrusionEntity, ExtrusionEntityCollection},
                materialize::ExtrusionPath,
                traversal::PreparedPostClassicTraversal,
            },
            types::{PostPerimeterInputPrintObject, RegionLayerIndex},
        },
        seam_candidates::{self, LayerSeamCandidates, SeamPerimeter},
    },
};

use super::{
    LayerPlan, PerimeterChoice, context,
    contour_continuation::{Contour, Layers},
    is_better,
};
use crate::project_slice::seam_placement::{
    candidate_penalty,
    paint::SeamPaint,
    precise_seam::{PreciseSeamWarnings, StrongModifier, WeakModifier},
    visibility,
};

pub(in crate::project_slice::seam_placement) struct PreparationInput<'a> {
    pub(in crate::project_slice::seam_placement) visibility:
        Option<&'a visibility::GlobalVisibility>,
    pub(in crate::project_slice::seam_placement) paint: Option<&'a SeamPaint>,
    pub(in crate::project_slice::seam_placement) precise: &'a [StrongModifier],
    pub(in crate::project_slice::seam_placement) weak: &'a [WeakModifier],
    pub(in crate::project_slice::seam_placement) warnings: &'a PreciseSeamWarnings,
    pub(in crate::project_slice::seam_placement) cancel: &'a CancelToken,
}

pub(in crate::project_slice::seam_placement) fn prepare(
    layers: (&[OrderedExtrusionLayer], &[f32]),
    traversal: &PreparedPostClassicTraversal,
    object_index: usize,
    input: PreparationInput<'_>,
) -> Result<Vec<LayerPlan>, SliceError> {
    let (layers, layer_zs) = layers;
    let PreparationInput {
        visibility,
        paint,
        precise,
        weak,
        warnings,
        cancel,
    } = input;
    let placement = traversal
        .print_object_config(object_index)
        .0
        .object
        .seam_position;
    let input = &traversal.objects[object_index]
        .predecessor
        .predecessor
        .predecessor
        .predecessor
        .object;
    let max_nozzle_diameter = traversal
        .resolved
        .views
        .full
        .project
        .print
        .nozzle_diameter
        .0
        .iter()
        .map(|value| value.0)
        .fold(0.0_f64, f64::max);
    let (post_region, layer_slices) = input.object.as_parts();
    let (planned_object, _, _) = post_region.as_parts();
    let compute_embedding = embedding_layers(layers);
    assert_eq!(layers.len(), compute_embedding.len());
    // `PrintObject::belt_truncate_layers_above`, BeltPurge.cpp:353-368: the purge prism has already
    // lost its top layers.
    let layer_slices = &layer_slices[..layers.len()];
    // SeamPlacer.cpp:1635-1734,2181-2194: candidate gathering, visibility scoring,
    // layer context (embedding/unsupported/overhang), and initial per-layer choices
    // are all per-layer independent; fuse them into a single parallel pass.
    crate::parallel::par_range_map_try(layers.len(), cancel, |index| {
        let regions = layer_regions(&layers[index], input, index);
        let mut plan = prepare_layer(
            &regions,
            layer_zs[index],
            traversal.scale,
            max_nozzle_diameter,
            LayerPreparation {
                placement,
                visibility,
                paint,
                precise,
                weak,
                warnings,
                layer_id: index,
                cancel,
            },
        )?;
        context::populate_layer(
            &mut plan,
            index,
            context::LayerPopulationInput {
                compute_embedding: compute_embedding[index],
                layer_slices,
                planned_layers: &planned_object.layers,
                scale: traversal.scale,
            },
        );
        if placement != ProcessSeamPosition::Nearest {
            plan.choices = Vec::with_capacity(plan.candidates.perimeters.len());
            for perimeter in &plan.candidates.perimeters {
                cancel.check()?;
                plan.choices.push(PerimeterChoice {
                    seam_index: best_candidate(perimeter, &plan),
                    final_position: None,
                    finalized: false,
                });
            }
        }
        Ok(plan)
    })
}

// SeamPlacer.cpp:1915-1929: immutable geometry, independent of choices.
pub(super) fn contours(layers: &[LayerPlan]) -> Layers {
    let build_layer = |layer: &LayerPlan| -> Vec<Contour> {
        layer
            .candidates
            .perimeters
            .iter()
            .map(|perimeter| Contour {
                points: layer.positions[perimeter.start_index..perimeter.end_index]
                    .iter()
                    .map(|point| [f64::from(point.x), f64::from(point.y)])
                    .collect(),
                hole: perimeter.is_hole,
                reliable: perimeter.contour_reliable,
                width: f64::from(perimeter.flow_width),
                nozzle: layer.max_nozzle_diameter,
                min: [0.0; 2],
                max: [0.0; 2],
                edge_index: Default::default(),
            })
            .collect()
    };
    #[cfg(all(
        feature = "parallel",
        any(not(target_arch = "wasm32"), feature = "wasm-threads")
    ))]
    if layers.len() > 1 {
        use rayon::prelude::*;
        return layers.par_iter().map(build_layer).collect();
    }
    layers.iter().map(build_layer).collect()
}

fn embedding_layers(layers: &[OrderedExtrusionLayer]) -> Vec<bool> {
    layers
        .iter()
        .map(|layer| {
            let mut regions = layer
                .islands
                .iter()
                .flat_map(|island| island.perimeter_regions.iter().copied());
            let Some(first) = regions.next() else {
                return false;
            };
            regions.any(|region| region != first)
        })
        .collect()
}

fn layer_regions<'a>(
    layer: &'a OrderedExtrusionLayer,
    input: &PostPerimeterInputPrintObject,
    layer_index: usize,
) -> Vec<seam_candidates::RegionPerimeters<'a>> {
    layer
        .islands
        .iter()
        .flat_map(|island| {
            island
                .entities
                .iter()
                .filter_map(|entity| match entity {
                    IslandPrintEntity::Perimeter(collection) => Some(collection),
                    IslandPrintEntity::Fill(_)
                    | IslandPrintEntity::FillCollection(_)
                    | IslandPrintEntity::Thin { .. } => None,
                })
                .zip(&island.perimeter_regions)
        })
        .map(|(collection, &region_index)| {
            let record_index = input.region_layer_record_index(RegionLayerIndex {
                region_index,
                layer_index,
            });
            let record = input.records[record_index]
                .as_ref()
                .expect("printing perimeter region has a flow record");
            seam_candidates::RegionPerimeters {
                collection: Some(collection),
                external_flow_width: record.ext_perimeter_flow.width,
                external_nozzle: record.ext_perimeter_flow.nozzle_diameter,
            }
        })
        .collect()
}

struct LayerPreparation<'a> {
    placement: ProcessSeamPosition,
    visibility: Option<&'a visibility::GlobalVisibility>,
    paint: Option<&'a SeamPaint>,
    precise: &'a [StrongModifier],
    weak: &'a [WeakModifier],
    warnings: &'a PreciseSeamWarnings,
    layer_id: usize,
    cancel: &'a CancelToken,
}

fn prepare_layer(
    regions: &[seam_candidates::RegionPerimeters<'_>],
    z: f32,
    scale: CoordinateScale,
    max_nozzle_diameter: f64,
    preparation: LayerPreparation<'_>,
) -> Result<LayerPlan, SliceError> {
    let LayerPreparation {
        placement,
        visibility,
        paint,
        precise,
        weak,
        warnings,
        layer_id,
        cancel,
    } = preparation;
    let collections = regions
        .iter()
        .map(|region| region.collection.expect("printing perimeter collection"))
        .collect::<Vec<_>>();
    let mut source_order = (0..collections.len()).collect::<Vec<_>>();
    source_order.sort_unstable_by_key(|&index| collections[index].source_order);
    let regions = source_order
        .iter()
        .map(|&index| seam_candidates::RegionPerimeters {
            collection: Some(collections[index]),
            external_flow_width: regions[index].external_flow_width,
            external_nozzle: regions[index].external_nozzle,
        })
        .collect::<Vec<_>>();
    let candidates = seam_candidates::generate_regions(
        &regions,
        z,
        scale,
        seam_candidates::SeamCandidatesInput {
            paint,
            strong: precise,
            weak,
            layer_id,
            warnings,
        },
    )?;
    let candidate_count = candidates.points.len();
    let mut scores = Vec::with_capacity(candidate_count);
    for candidate in &candidates.points {
        cancel.check()?;
        scores.push(candidate_penalty(candidate, visibility, placement));
    }
    let positions = candidates
        .points
        .iter()
        .map(|candidate| {
            let position = candidate.position;
            super::Vec3::new(position.x, position.y, position.z)
        })
        .collect::<Vec<_>>();
    let point_tree = super::PointKdTree::new(&positions);
    let association = PerimeterAssociation {
        candidates: &candidates,
        positions: &positions,
        point_tree: &point_tree,
        z,
        scale,
    };
    let collection_perimeters = collections
        .iter()
        .map(|collection| association.collection_map(collection))
        .collect();
    Ok(LayerPlan {
        placement,
        candidates,
        choices: Vec::new(),
        collection_perimeters,
        scores,
        z,
        max_nozzle_diameter,
        overhangs: vec![0.0; candidate_count],
        unsupported_distances: None,
        embedded_distances: vec![0.0; candidate_count],
        positions,
        point_tree,
    })
}

struct PerimeterAssociation<'a> {
    candidates: &'a LayerSeamCandidates,
    positions: &'a [super::Vec3],
    point_tree: &'a super::PointKdTree,
    z: f32,
    scale: CoordinateScale,
}

impl PerimeterAssociation<'_> {
    fn collection_map(&self, collection: &ExtrusionEntityCollection) -> Vec<usize> {
        collection
            .entities
            .iter()
            .map(|entity| {
                let paths = match entity {
                    ExtrusionEntity::Loop(ordered) => &ordered.extrusion_loop.paths,
                    ExtrusionEntity::MultiPath(multi_path) => &multi_path.paths,
                    ExtrusionEntity::Path(path) => std::slice::from_ref(path),
                };
                self.closest_perimeter(paths)
            })
            .collect()
    }

    fn closest_perimeter(&self, paths: &[ExtrusionPath]) -> usize {
        let point_count = paths.iter().map(|path| path.polyline.points.len()).sum();
        let mut path_index = 0;
        let mut point_index = 0;
        let mut candidate_index = 0;
        let mut closest_perimeter = None;
        for _ in 0..point_count {
            let point = paths[path_index].polyline.points[point_index];
            // `SeamPlacer.cpp:2356`: `unscaled<float>(closest_point.foot_pt)` (`Point.hpp:711-714`).
            let scale_f32 = self.scale.factor() as f32;
            candidate_index = self.point_tree.closest(
                self.positions,
                super::Vec3::new(
                    point.x as f32 * scale_f32,
                    point.y as f32 * scale_f32,
                    self.z,
                ),
            );
            let perimeter_index = self.candidates.points[candidate_index].perimeter_index;
            if closest_perimeter == Some(perimeter_index) {
                break;
            }
            closest_perimeter = Some(perimeter_index);
            point_index += 1;
            if point_index == paths[path_index].polyline.points.len() {
                path_index = (path_index + 1) % paths.len();
                point_index = 0;
            }
        }
        self.candidates.points[candidate_index].perimeter_index
    }
}

fn best_candidate(perimeter: &SeamPerimeter, layer: &LayerPlan) -> usize {
    let mut best = perimeter.start_index;
    for index in perimeter.start_index + 1..perimeter.end_index {
        if is_better(layer, index, best) {
            best = index;
        }
    }
    best
}
