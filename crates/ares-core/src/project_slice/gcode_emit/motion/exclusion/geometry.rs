//! `ExclusionVolumeTravelAvoidance` routing spaces and reroute predicate
//! (`ExclusionVolumeTravelAvoidance.cpp:430-720`).

use crate::SliceError;
use crate::bed_exclusion::BedExcludeRegion;
use crate::geometry::{
    BoundingBox, ClipperError, CoordinateScale, ExPolygon, FillRule, JoinType, Point, Polygon,
    offset_expolygons, union_ex,
};

const Z_EPSILON_MM: f64 = 1e-6;

mod predicate;

struct Region {
    polygon: Polygon,
    z_min: f64,
    z_max: f64,
}

struct Space {
    regions: Vec<Region>,
    region_bboxes: Vec<BoundingBox>,
    valid_bed: Vec<ExPolygon>,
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
        &self,
        space: &Space,
        z_min: f64,
        z_max: f64,
    ) -> Result<Option<Vec<ExPolygon>>, SliceError> {
        let footprints: Vec<Polygon> = space
            .regions
            .iter()
            .filter(|region| {
                region.polygon.points().len() >= 3
                    && region.z_max >= region.z_min
                    && z_ranges_overlap(z_min, z_max, region.z_min, region.z_max)
            })
            .map(|region| region.polygon.clone())
            .collect();
        if footprints.is_empty() {
            return Ok(None);
        }
        let mut obstacles = union_ex(&footprints, FillRule::NonZero).map_err(geometry_error)?;
        if self.clearance > 0 {
            obstacles = offset_expolygons(&obstacles, self.clearance as f32, JoinType::Miter, 3.0)
                .map_err(geometry_error)?;
        }
        Ok((!obstacles.is_empty()).then_some(obstacles))
    }

    pub(super) fn would_reroute(
        &self,
        extruder_id: usize,
        travel: &[Point],
        start_z: f64,
        end_z: f64,
    ) -> Result<bool, SliceError> {
        if travel.len() < 2 {
            return Ok(false);
        }
        let Some(space) = self.spaces.get(extruder_id) else {
            return Ok(false);
        };
        if space.regions.is_empty() {
            return Ok(false);
        }
        let z_min = start_z.min(end_z);
        let z_max = start_z.max(end_z);
        let Some(travel_bbox) = BoundingBox::from_points(travel.iter().copied()) else {
            return Ok(false);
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
            return Ok(false);
        }
        let Some(active) = self.active_obstacles(space, z_min, z_max)? else {
            return Ok(false);
        };
        let start = travel[0];
        let end = travel[travel.len() - 1];
        if self
            .active_obstacles(space, start_z, start_z)?
            .is_some_and(|obstacles| {
                predicate::point_in_expolygons_interior(&obstacles, start, self.boundary_epsilon)
            })
        {
            return Ok(false);
        }
        if self
            .active_obstacles(space, end_z, end_z)?
            .is_some_and(|obstacles| {
                predicate::point_in_expolygons_interior(&obstacles, end, self.boundary_epsilon)
            })
        {
            return Ok(false);
        }
        let mut needs_reroute = false;
        for pair in travel.windows(2) {
            if predicate::segment_enters_expolygons_interior(
                pair[0],
                pair[1],
                &active,
                self.boundary_epsilon,
            ) {
                needs_reroute = true;
                break;
            }
        }
        if !needs_reroute {
            return Ok(false);
        }
        let start_outside_bed = !space.valid_bed.is_empty()
            && !predicate::point_in_expolygons(&space.valid_bed, start, true);
        let end_outside_bed = !space.valid_bed.is_empty()
            && !predicate::point_in_expolygons(&space.valid_bed, end, true);
        if !predicate::routed_polyline_inside_bed(
            travel,
            &space.valid_bed,
            start_outside_bed,
            end_outside_bed,
        ) {
            return Ok(false);
        }
        Ok(true)
    }
}
