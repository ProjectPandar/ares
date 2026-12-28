// Source boundary: OrcaSlicer v2.4.2 `GCode.cpp:4982-5000,5010-5068,8220-8249`
// island membership and sortable collection flattening.

mod tool_regions;
mod volume;
pub(in crate::project_slice) use tool_regions::{
    RegionToolUsage, fill_collection_usage, fill_role, gap_role, is_inner_wall, wall_role,
};

use crate::{
    geometry::{Coord, CoordinateScale, ExPolygon, Point, fixed_gcc_sort_by},
    project_slice::{
        fill_entities::{
            FillExtrusionCollection, FillExtrusionEntity, LayerFillEntities,
            PreparedPostFillEntities,
        },
        perimeters::classic::{
            entity_collections::{ExtrusionEntity, ExtrusionEntityCollection},
            gap_extrusion::GapFillEntity,
        },
    },
};

#[derive(Clone, Debug, PartialEq)]
pub(in crate::project_slice) enum IslandInfillEntity {
    Fill(FillExtrusionEntity),
    FillCollection(FillExtrusionCollection),
    Thin(GapFillEntity),
}

#[derive(Clone, Debug, Default, PartialEq)]
pub(in crate::project_slice) struct ExtrusionIsland {
    // Canonical region and original collection identity, before path flattening.
    pub(in crate::project_slice) infills: Vec<(usize, usize, IslandInfillEntity)>,
    pub(in crate::project_slice) perimeters: Vec<(usize, ExtrusionEntityCollection)>,
}

#[derive(Clone, Debug, PartialEq)]
pub(in crate::project_slice) struct LayerExtrusionIslands {
    pub(in crate::project_slice) islands: Vec<ExtrusionIsland>,
    pub(in crate::project_slice) tool_regions: Vec<RegionToolUsage>,
    pub(in crate::project_slice) wiping_volumes: volume::LayerVolumes,
}

pub(in crate::project_slice) struct PreparedPostExtrusionIslands {
    pub(in crate::project_slice) predecessor: PreparedPostFillEntities,
    pub(in crate::project_slice) objects: Vec<Vec<LayerExtrusionIslands>>,
}

struct ObjectIslandJob<'a> {
    layers: &'a mut [LayerFillEntities],
    layer_slices: &'a [Vec<ExPolygon>],
    capture_wiping: bool,
}

pub(in crate::project_slice) fn prepare(
    mut predecessor: PreparedPostFillEntities,
) -> PreparedPostExtrusionIslands {
    let objects = {
        let traversal = &predecessor
            .predecessor
            .predecessor
            .predecessor
            .predecessor
            .predecessor;
        let scale = traversal.scale;
        let jobs = traversal
            .objects
            .iter()
            .zip(&mut predecessor.objects)
            .map(|(source, layers)| {
                let prelude = &source
                    .predecessor
                    .predecessor
                    .predecessor
                    .predecessor
                    .object;
                let source_index = prelude.identity().0;
                let object_options = &traversal
                    .resolved
                    .objects
                    .iter()
                    .find(|object| object.source_object_index == source_index)
                    .expect("prepared object retains resolved owner")
                    .object;
                let capture_wiping =
                    object_options.flush_into_infill.0 || object_options.flush_into_objects.0;
                let (compensated, _) = prelude.as_parts();
                let (_, layer_slices) = compensated.as_parts();
                ObjectIslandJob {
                    layers: layers.as_mut_slice(),
                    layer_slices,
                    capture_wiping,
                }
            })
            .collect::<Vec<_>>();
        assign_all_objects(jobs, scale)
    };
    PreparedPostExtrusionIslands {
        predecessor,
        objects,
    }
}

pub(in crate::project_slice) fn prepare_loaded_layers(
    layers: &mut [LayerFillEntities],
    layer_slices: &[Vec<ExPolygon>],
    scale: CoordinateScale,
    capture_wiping: bool,
) -> Vec<LayerExtrusionIslands> {
    layers
        .iter_mut()
        .zip(layer_slices)
        .map(|(layer, slices)| assign_layer(layer, slices, scale, capture_wiping))
        .collect()
}

fn assign_all_objects(
    jobs: Vec<ObjectIslandJob<'_>>,
    scale: CoordinateScale,
) -> Vec<Vec<LayerExtrusionIslands>> {
    #[cfg(all(feature = "parallel", not(target_arch = "wasm32")))]
    if jobs.iter().map(|job| job.layers.len()).sum::<usize>() > 1 {
        use rayon::prelude::*;
        return jobs
            .into_par_iter()
            .map(|job| assign_object_parallel(job, scale))
            .collect();
    }
    jobs.into_iter()
        .map(|job| {
            job.layers
                .iter_mut()
                .zip(job.layer_slices)
                .map(|(layer, slices)| assign_layer(layer, slices, scale, job.capture_wiping))
                .collect()
        })
        .collect()
}

#[cfg(all(feature = "parallel", not(target_arch = "wasm32")))]
fn assign_object_parallel(
    job: ObjectIslandJob<'_>,
    scale: CoordinateScale,
) -> Vec<LayerExtrusionIslands> {
    use rayon::prelude::*;
    job.layers
        .par_iter_mut()
        .zip(job.layer_slices.par_iter())
        .map(|(layer, slices)| assign_layer(layer, slices, scale, job.capture_wiping))
        .collect()
}

fn assign_layer(
    layer: &mut LayerFillEntities,
    slices: &[ExPolygon],
    scale: CoordinateScale,
    capture_wiping: bool,
) -> LayerExtrusionIslands {
    // Print.cpp plans wiping before collection flattening and path simplification.
    let wiping_volumes = if capture_wiping {
        volume::collect(layer, scale)
    } else {
        volume::LayerVolumes::default()
    };
    let tool_regions = tool_regions::collect(layer);
    let lookup = IslandLookup::new(slices);
    let mut islands = (0..=slices.len())
        .map(|_| ExtrusionIsland::default())
        .collect::<Vec<_>>();

    let collections = std::mem::take(&mut layer.collections);
    let regular_collections = collections
        .iter()
        .filter(|collection| !collection.is_ironing())
        .count();
    let thin_fills = std::mem::take(&mut layer.thin_fills);
    let thin_count = thin_fills.len();
    let collection_regions = layer
        .collection_ranges
        .iter()
        .flat_map(|(region, range)| std::iter::repeat_n(*region, range.len()));
    let mut regular_index = 0;
    let mut ironing_index = 0;
    for (region, collection) in collection_regions.zip(collections) {
        let source_order = if collection.is_ironing() {
            let order = regular_collections + thin_count + ironing_index;
            ironing_index += 1;
            order
        } else {
            let order = regular_index;
            regular_index += 1;
            order
        };
        let island = lookup.island(collection.first_point());
        if collection.no_sort {
            islands[island].infills.push((
                region,
                source_order,
                IslandInfillEntity::FillCollection(collection),
            ));
        } else {
            islands[island].infills.extend(
                collection
                    .entities
                    .into_iter()
                    .map(|entity| (region, source_order, IslandInfillEntity::Fill(entity))),
            );
        }
    }
    let perimeters = std::mem::take(&mut layer.perimeters);
    let perimeter_regions = layer
        .perimeter_ranges
        .iter()
        .enumerate()
        .flat_map(|(region, range)| std::iter::repeat_n(region, range.len()));
    for (source_order, (region, mut perimeter)) in perimeter_regions.zip(perimeters).enumerate() {
        perimeter.source_order = source_order;
        let island = lookup.wall_island(&perimeter);
        islands[island].perimeters.push((region, perimeter));
    }
    let thin_regions = layer
        .thin_fill_ranges
        .iter()
        .enumerate()
        .flat_map(|(region, range)| std::iter::repeat_n(region, range.len()));
    for (source_order, (region, thin)) in thin_regions.zip(thin_fills).enumerate() {
        let island = lookup.island(thin_first_point(&thin));
        islands[island].infills.push((
            region,
            regular_collections + source_order,
            IslandInfillEntity::Thin(thin),
        ));
    }
    LayerExtrusionIslands {
        islands,
        tool_regions,
        wiping_volumes,
    }
}

fn thin_first_point(entity: &GapFillEntity) -> Point {
    let point = match entity {
        GapFillEntity::Path(path) => path.polyline.points[0],
        GapFillEntity::Loop(paths) => paths[0].polyline.points[0],
    };
    Point::new(point.x, point.y)
}

/// `slices_test_order` and `point_inside_surface` (`GCode.cpp:7134-7151`).
pub(in crate::project_slice) struct IslandLookup<'a> {
    slices: &'a [ExPolygon],
    bounds: Vec<Bounds>,
    order: Vec<usize>,
}

impl<'a> IslandLookup<'a> {
    pub(in crate::project_slice) fn new(slices: &'a [ExPolygon]) -> Self {
        let bounds = slices.iter().map(contour_bounds).collect::<Vec<_>>();
        let mut order = (0..slices.len()).collect::<Vec<_>>();
        fixed_gcc_sort_by(&mut order, |left, right| {
            bounds[*left].area() < bounds[*right].area()
        });
        Self {
            slices,
            bounds,
            order,
        }
    }

    pub(in crate::project_slice) fn wall_island(&self, wall: &ExtrusionEntityCollection) -> usize {
        let first = &wall.entities[0];
        // Native looks walls up before `extrude_loop` moves their start to the seam.
        if let ExtrusionEntity::Loop(ordered) = first
            && let Some(&[start, ..]) = ordered.pre_seam_polyline.as_deref()
        {
            return self.island(start);
        }
        let start = first.first_point3();
        self.island(Point::new(start.x, start.y))
    }

    fn island(&self, point: Point) -> usize {
        self.order
            .iter()
            .copied()
            .find(|&index| {
                self.bounds[index].contains(point) && self.slices[index].contour().contains(&point)
            })
            .unwrap_or(self.slices.len())
    }
}

#[derive(Clone, Copy)]
struct Bounds {
    min_x: Coord,
    min_y: Coord,
    max_x: Coord,
    max_y: Coord,
}

impl Bounds {
    fn contains(self, point: Point) -> bool {
        point.x() >= self.min_x
            && point.x() < self.max_x
            && point.y() >= self.min_y
            && point.y() < self.max_y
    }

    fn area(self) -> i128 {
        i128::from(self.max_x - self.min_x) * i128::from(self.max_y - self.min_y)
    }
}

fn contour_bounds(expolygon: &ExPolygon) -> Bounds {
    let first = expolygon.contour().points()[0];
    expolygon.contour().points().iter().copied().fold(
        Bounds {
            min_x: first.x(),
            min_y: first.y(),
            max_x: first.x(),
            max_y: first.y(),
        },
        |bounds, point| Bounds {
            min_x: bounds.min_x.min(point.x()),
            min_y: bounds.min_y.min(point.y()),
            max_x: bounds.max_x.max(point.x()),
            max_y: bounds.max_y.max(point.y()),
        },
    )
}
