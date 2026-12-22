//! `ExclusionVolumeTravelAvoidance` routing spaces and reroute predicate
//! (`ExclusionVolumeTravelAvoidance.cpp:430-720`).

use crate::SliceError;
use crate::bed_exclusion::BedExcludeRegion;
use crate::geometry::{
    BoundingBox, ClipperError, CoordinateScale, ExPolygon, FillRule, JoinType, Point, Polygon,
    offset_expolygons, union_ex,
};
use std::collections::HashMap;
use std::rc::Rc;

const Z_EPSILON_MM: f64 = 1e-6;

mod predicate;
mod route;

struct Region {
    polygon: Polygon,
    z_min: f64,
    z_max: f64,
}

struct Space {
    regions: Vec<Region>,
    region_bboxes: Vec<BoundingBox>,
    valid_bed: Vec<ExPolygon>,
    obstacle_cache: HashMap<Vec<usize>, Rc<Vec<ExPolygon>>>,
}

pub(in crate::project_slice::gcode_emit) struct Volumes {
    spaces: Vec<Space>,
    clearance: i64,
    boundary_epsilon: f64,
    nozzle_count: usize,
    pub(super) scale: CoordinateScale,
}

fn geometry_error(error: ClipperError) -> SliceError {
    SliceError::InvalidInput(format!("exclusion volume geometry: {error:?}"))
}

pub(super) struct Input<'a> {
    pub regions_by_extruder: Vec<Vec<BedExcludeRegion>>,
    pub max_nozzle_diameter: f64,
    pub nozzle_count: usize,
    pub extruder_offsets: &'a [(f64, f64)],
    pub plate_origin: (f64, f64),
    pub base_bed: Option<&'a Polygon>,
    pub scale: CoordinateScale,
}

pub(super) fn build(input: Input<'_>) -> Result<Option<Volumes>, SliceError> {
    let Input {
        regions_by_extruder,
        max_nozzle_diameter,
        nozzle_count,
        extruder_offsets,
        plate_origin,
        base_bed,
        scale,
    } = input;
    let minimum_clearance = scale.scaled_delta(1e-4).trunc() as i64;
    let configured_clearance = scale
        .scaled_delta(0.05_f64.max(0.1 * max_nozzle_diameter))
        .trunc() as i64;
    let clearance = minimum_clearance.max(configured_clearance);
    let boundary_epsilon = scale.scaled_delta(1e-4).max(scale.scaled_delta(0.005));
    let mut spaces = Vec::with_capacity(regions_by_extruder.len());
    for (extruder_id, regions) in regions_by_extruder.into_iter().enumerate() {
        let offset = extruder_offsets
            .get(extruder_id)
            .copied()
            .unwrap_or((0.0, 0.0));
        let translation = (
            scale.scaled_delta(plate_origin.0 - offset.0).trunc() as i64,
            scale.scaled_delta(plate_origin.1 - offset.1).trunc() as i64,
        );
        let mut space = Space {
            regions: Vec::new(),
            region_bboxes: Vec::new(),
            valid_bed: Vec::new(),
            obstacle_cache: HashMap::new(),
        };
        for region in regions {
            if !region.is_collision_volume() {
                continue;
            }
            let polygon = translate(scaled_polygon(&region.polygon, scale), translation);
            let Some(mut bbox) = BoundingBox::from_polygon(&polygon) else {
                continue;
            };
            bbox.offset(clearance);
            space.regions.push(Region {
                polygon,
                z_min: region.z_min,
                z_max: region.z_max,
            });
            space.region_bboxes.push(bbox);
        }
        if let Some(bed) = base_bed.filter(|bed| bed.points().len() >= 3) {
            let mut bed_shape = translate(bed.clone(), translation);
            if !bed_shape.is_counter_clockwise() {
                bed_shape.reverse();
            }
            let expanded = ExPolygon::new(bed_shape.clone(), Vec::new());
            let shrunk = offset_expolygons(
                std::slice::from_ref(&expanded),
                -(clearance as f32),
                JoinType::Miter,
                3.0,
            )
            .map_err(geometry_error)?;
            space.valid_bed = if shrunk.is_empty() {
                union_ex(std::slice::from_ref(&bed_shape), FillRule::NonZero)
                    .map_err(geometry_error)?
            } else {
                shrunk
            };
        }
        spaces.push(space);
    }
    if spaces.iter().all(|space| space.regions.is_empty()) {
        return Ok(None);
    }
    Ok(Some(Volumes {
        spaces,
        clearance,
        boundary_epsilon,
        nozzle_count,
        scale,
    }))
}

fn scaled_polygon(polygon: &Polygon, scale: CoordinateScale) -> Polygon {
    if scale == CoordinateScale::Normal {
        return polygon.clone();
    }
    let normal = CoordinateScale::Normal;
    Polygon::new(
        polygon
            .points()
            .iter()
            .map(|point| {
                let rescale = |coord| {
                    scale
                        .checked_scale_rounded(normal.unscale(coord))
                        .unwrap_or(coord)
                };
                Point::new(rescale(point.x()), rescale(point.y()))
            })
            .collect(),
    )
}

fn translate(polygon: Polygon, translation: (i64, i64)) -> Polygon {
    Polygon::new(
        polygon
            .points()
            .iter()
            .map(|point| Point::new(point.x() + translation.0, point.y() + translation.1))
            .collect(),
    )
}

fn z_ranges_overlap(first_min: f64, first_max: f64, second_min: f64, second_max: f64) -> bool {
    let (first_min, first_max) = if first_min > first_max {
        (first_max, first_min)
    } else {
        (first_min, first_max)
    };
    let (second_min, second_max) = if second_min > second_max {
        (second_max, second_min)
    } else {
        (second_min, second_max)
    };
    first_max >= second_min - Z_EPSILON_MM && first_min <= second_max + Z_EPSILON_MM
}

impl Volumes {
    pub(super) fn nozzle_count(&self) -> usize {
        self.nozzle_count
    }

    pub(super) fn has_regions(&self, extruder_id: usize) -> bool {
        self.spaces
            .get(extruder_id)
            .is_some_and(|space| !space.regions.is_empty())
    }

    fn active_obstacles(
        &mut self,
        space_idx: usize,
        z_min: f64,
        z_max: f64,
    ) -> Result<Option<Rc<Vec<ExPolygon>>>, SliceError> {
        let (ids, cached) = {
            let space = &self.spaces[space_idx];
            let ids: Vec<usize> = space
                .regions
                .iter()
                .enumerate()
                .filter_map(|(region_id, region)| {
                    z_ranges_overlap(z_min, z_max, region.z_min, region.z_max).then_some(region_id)
                })
                .collect();
            let cached = space.obstacle_cache.get(&ids).cloned();
            (ids, cached)
        };
        if ids.is_empty() {
            return Ok(None);
        }
        if let Some(cached) = cached {
            return Ok((!cached.is_empty()).then_some(cached));
        }
        let clearance = self.clearance;
        let footprints: Vec<Polygon> = {
            let space = &self.spaces[space_idx];
            ids.iter()
                .filter_map(|&region_id| {
                    let region = &space.regions[region_id];
                    (region.polygon.points().len() >= 3
                        && region.z_max >= region.z_min
                        && z_ranges_overlap(z_min, z_max, region.z_min, region.z_max))
                    .then(|| region.polygon.clone())
                })
                .collect()
        };
        let mut obstacles = if footprints.is_empty() {
            Vec::new()
        } else {
            union_ex(&footprints, FillRule::NonZero).map_err(geometry_error)?
        };
        if clearance > 0 && !obstacles.is_empty() {
            obstacles = offset_expolygons(&obstacles, clearance as f32, JoinType::Miter, 3.0)
                .map_err(geometry_error)?;
        }
        let obstacles = Rc::new(obstacles);
        self.spaces[space_idx]
            .obstacle_cache
            .insert(ids, Rc::clone(&obstacles));
        Ok((!obstacles.is_empty()).then_some(obstacles))
    }

    pub(super) fn route(
        &mut self,
        extruder_id: usize,
        travel: &[Point],
        start_z: f64,
        end_z: f64,
    ) -> Result<Option<Vec<Point>>, SliceError> {
        if travel.len() < 2 {
            return Ok(None);
        }
        let Some(space) = self.spaces.get(extruder_id) else {
            return Ok(None);
        };
        if space.regions.is_empty() {
            return Ok(None);
        }
        let z_min = start_z.min(end_z);
        let z_max = start_z.max(end_z);
        let Some(travel_bbox) = BoundingBox::from_points(travel.iter().copied()) else {
            return Ok(None);
        };
        let mut has_active_z = false;
        let mut may_intersect = false;
        for (region_id, region) in space.regions.iter().enumerate() {
            if !z_ranges_overlap(z_min, z_max, region.z_min, region.z_max) {
                continue;
            }
            has_active_z = true;
            if space
                .region_bboxes
                .get(region_id)
                .is_some_and(|bbox| bbox.overlap(travel_bbox))
            {
                may_intersect = true;
                break;
            }
        }
        if !has_active_z || !may_intersect {
            return Ok(None);
        }
        let Some(active) = self.active_obstacles(extruder_id, z_min, z_max)? else {
            return Ok(None);
        };
        let start_obstacles = self.active_obstacles(extruder_id, start_z, start_z)?;
        let end_obstacles = self.active_obstacles(extruder_id, end_z, end_z)?;
        let start_obstacles = start_obstacles.as_deref().map(Vec::as_slice);
        let end_obstacles = end_obstacles.as_deref().map(Vec::as_slice);
        let space = &self.spaces[extruder_id];
        let outcome = route::reroute(route::RouteRequest {
            travel,
            active: &active,
            valid_bed: &space.valid_bed,
            start_obstacles,
            end_obstacles,
            boundary_epsilon: self.boundary_epsilon,
        });
        match outcome {
            route::Outcome::Unchanged => Ok(None),
            route::Outcome::Rerouted(path) => Ok(Some(path)),
            route::Outcome::Failed(failure) => Err(SliceError::UnsupportedProjectFeature(format!(
                "bed_exclude_volumes travel avoidance: {}",
                failure.detail()
            ))),
        }
    }
}
