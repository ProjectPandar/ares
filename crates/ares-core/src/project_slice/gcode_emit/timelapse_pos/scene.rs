//! `TimelapsePosPicker.cpp:63–138`: bed, exclusion and per-extruder printable areas.

use crate::bed_exclusion::get_bed_excluded_regions_at;
use crate::geometry::{
    self, BoundingBox, ClipperError, CoordinateScale, ExPolygon, FillRule, Point, Polygon,
};
use crate::project_slice::perimeters::classic::traversal::PreparedPostClassicTraversal;
use crate::{DynamicPrintConfig, ProcessPrintSequence, SliceError};

use super::{expand_object_projection, scale_round, scale_trunc};
use crate::project_slice::gcode_emit::wipe_tower;

const EPSILON: f64 = 1.0e-4;

pub(super) struct Scene {
    bed: Polygon,
    extruder_areas: Vec<Vec<ExPolygon>>,
    plate_height: i32,
    plate_width: i32,
    scale: CoordinateScale,
}

impl Scene {
    pub(super) fn new(
        traversal: &PreparedPostClassicTraversal,
        tower: Option<&wipe_tower::Integration>,
    ) -> Result<Self, SliceError> {
        let full = &traversal.resolved.views.full;
        let print = &full.process.print;
        let printer = &full.printer.remaining;
        let scale = traversal.scale;
        let config = DynamicPrintConfig::new(full)
            .map_err(|error| SliceError::InvalidInput(format!("{error:?}")))?;
        let bed = points_polygon(
            printer
                .printable_area
                .0
                .iter()
                .map(|point| (point.x, point.y)),
            scale,
        );
        let bounds = BoundingBox::from_polygon(&bed)
            .ok_or_else(|| SliceError::InvalidInput("printable area is empty".into()))?;
        let plate_height = scale.unscale(bounds.max().y()) as i32;
        let plate_width = scale.unscale(bounds.max().x()) as i32;
        let mut exclude_polygons = Vec::new();
        for region in get_bed_excluded_regions_at(&config, scale) {
            if region.has_z_range && region.z_min > EPSILON {
                continue;
            }
            if region.z_max <= EPSILON {
                continue;
            }
            exclude_polygons.push(region.polygon);
        }
        let excluded = geometry::union_ex_at(&exclude_polygons, FillRule::NonZero, scale)
            .map_err(slice_error)?;
        let bed_ex = [ExPolygon::new(bed.clone(), Vec::new())];
        let printable =
            geometry::difference_ex_at(&bed_ex, &excluded, scale).map_err(slice_error)?;
        let tower_polygon = tower
            .and_then(|tower| {
                let (mm_bounds, position) =
                    tower.timelapse_footprint(print.wipe_tower_rotation_angle.0 as f32, scale);
                tower_footprint(mm_bounds, position, scale)
            })
            .map(|polygon| {
                expand_object_projection(
                    &polygon,
                    print.print_sequence == ProcessPrintSequence::ByObject,
                    true,
                    printer.extruder_clearance_radius.0,
                    scale,
                )
            })
            .transpose()
            .map_err(slice_error)?
            .flatten();
        let printable = if let Some(tower_polygon) = tower_polygon {
            geometry::difference_ex_at(
                &printable,
                &[ExPolygon::new(tower_polygon, Vec::new())],
                scale,
            )
            .map_err(slice_error)?
        } else {
            printable
        };
        let extruder_count = full.project.print.nozzle_diameter.0.len();
        let configured = &printer.extruder_printable_area.0;
        let mut extruder_areas = Vec::with_capacity(extruder_count);
        for index in 0..extruder_count {
            let mut printable_area = printable.clone();
            if let Some(points) = configured.get(index) {
                let extruder_polygon =
                    points_polygon(points.iter().map(|point| (point.x, point.y)), scale);
                printable_area = geometry::intersection_ex_at(
                    &printable_area,
                    &[ExPolygon::new(extruder_polygon, Vec::new())],
                    scale,
                )
                .map_err(slice_error)?;
            }
            extruder_areas.push(printable_area);
        }
        Ok(Self {
            bed,
            extruder_areas,
            plate_height,
            plate_width,
            scale,
        })
    }

    pub(super) fn bed(&self) -> &Polygon {
        &self.bed
    }

    pub(super) fn plate_height(&self) -> i32 {
        self.plate_height
    }

    pub(super) fn plate_width(&self) -> i32 {
        self.plate_width
    }

    pub(super) fn printable_for(&self, extruder: usize) -> Vec<ExPolygon> {
        self.extruder_areas
            .get(extruder)
            .cloned()
            .unwrap_or_default()
    }

    /// `pick_pos_for_all_layer` (:613–617): intersect the first two extruder
    /// printable regions when both exist; one extruder uses its own; none is empty.
    pub(super) fn smooth_printable(&self) -> Result<Vec<ExPolygon>, ClipperError> {
        match self.extruder_areas.len() {
            0 => Ok(Vec::new()),
            1 => Ok(self.extruder_areas[0].clone()),
            _ => geometry::intersection_ex_at(
                &self.extruder_areas[0],
                &self.extruder_areas[1],
                self.scale,
            ),
        }
    }
}

fn points_polygon(points: impl IntoIterator<Item = (f64, f64)>, scale: CoordinateScale) -> Polygon {
    Polygon::new(
        points
            .into_iter()
            .map(|(x, y)| Point::new(scale_trunc(x, scale), scale_trunc(y, scale)))
            .collect(),
    )
}

fn tower_footprint(
    bounds: [[f64; 2]; 2],
    position: [f32; 2],
    scale: CoordinateScale,
) -> Option<Polygon> {
    let [[min_x, min_y], [max_x, max_y]] = bounds;
    if !(min_x.is_finite() && min_y.is_finite() && max_x.is_finite() && max_y.is_finite()) {
        return None;
    }
    let base_x = scale_round((position[0] as i64) as f64, scale);
    let base_y = scale_round((position[1] as i64) as f64, scale);
    let corner = |x: f64, y: f64| {
        Point::new(
            scale_round(x, scale) + base_x,
            scale_round(y, scale) + base_y,
        )
    };
    Some(Polygon::new(vec![
        corner(min_x, min_y),
        corner(max_x, min_y),
        corner(max_x, max_y),
        corner(min_x, max_y),
    ]))
}
fn slice_error(error: ClipperError) -> SliceError {
    SliceError::InvalidInput(format!("{error:?}"))
}
