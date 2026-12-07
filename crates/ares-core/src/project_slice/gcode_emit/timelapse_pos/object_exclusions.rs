//! `TimelapsePosPicker.cpp:144–189,335–371,563–582`: current-layer exclusions.

use crate::geometry::{self, ClipperError, ExPolygon, FillRule, JoinType, Point, Polygon};
use crate::project_slice::perimeters::classic::traversal::PreparedPostClassicTraversal;

use super::{bounding_box_polygon, camera_limit_polygon, footprint, scale};

struct InstanceProjection {
    min_z: i32,
    max_z: i32,
    polygon: Polygon,
}

pub(in crate::project_slice::gcode_emit) struct ObjectExclusions {
    projections: Vec<InstanceProjection>,
    camera: Vec<ExPolygon>,
    center: Point,
}

impl ObjectExclusions {
    pub(super) fn new(
        traversal: &PreparedPostClassicTraversal,
        (offset_x, offset_y): (f64, f64),
        clearance: f64,
    ) -> Result<Self, ClipperError> {
        // init (GCode.cpp:3412) takes the writer's float offset as a coord_t point.
        let offset_x = f64::from((offset_x as f32).trunc());
        let offset_y = f64::from((offset_y as f32).trunc());
        let radius = (clearance * 0.5 * 1.0e6) as f32;
        let mut projections = Vec::new();
        let mut cameras = Vec::new();
        let mut sum = [0.0; 2];
        let mut count = 0;
        let instances = (0..traversal.objects.len()).flat_map(|index| {
            let (resolved, group) = traversal.print_object_config(index);
            let object = &traversal.project.objects()[resolved.source_object_index];
            group
                .instance_indices
                .iter()
                .enumerate()
                .map(move |(copy, &instance)| (object, &object.instances()[instance], copy == 0))
        });
        for (object, instance, first) in instances {
            let (min, max) = footprint::instance_model_bounds(object, instance)
                .expect("print instance has model-part bounds");
            let bounds = (
                min.x - offset_x,
                min.y - offset_y,
                max.x - offset_x,
                max.y - offset_y,
            );
            if first {
                cameras.push(camera_limit_polygon(bounds, clearance));
            }
            // get_objects_center rounds the endpoints before averaging in float.
            sum[0] += f64::from((bounds.0.round() + bounds.2.round()) as f32 * 0.5);
            sum[1] += f64::from((bounds.1.round() + bounds.3.round()) as f32 * 0.5);
            count += 1;
            let expanded = geometry::raw_offset_paths(
                &[bounding_box_polygon(bounds)],
                radius,
                JoinType::Miter,
                3.0,
            )?;
            if let Some(polygon) = expanded.into_iter().next() {
                projections.push(InstanceProjection {
                    min_z: min.z as i32,
                    max_z: max.z as i32,
                    polygon,
                });
            }
        }
        let center = if count == 0 {
            Point::new(0, 0)
        } else {
            Point::new(
                scale(sum[0] / f64::from(count)),
                scale(sum[1] / f64::from(count)),
            )
        };
        Ok(Self {
            projections,
            camera: geometry::union_ex(&cameras, FillRule::NonZero)?,
            center,
        })
    }

    pub(super) fn center(&self) -> Point {
        self.center
    }

    pub(super) fn on_layer(&self, (low, high): (i32, i32)) -> Result<Vec<ExPolygon>, ClipperError> {
        let projections = self
            .projections
            .iter()
            .filter(|instance| instance.min_z <= high && low <= instance.max_z)
            .map(|instance| instance.polygon.clone())
            .collect::<Vec<_>>();
        let layer_slices = geometry::union_ex(&projections, FillRule::NonZero)?;
        geometry::union_expolygons(&layer_slices, &self.camera)
    }
}
