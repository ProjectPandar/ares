//! `TimelapsePosPicker.cpp:641–683`: `get_is_clear_to_x0`.

use crate::geometry::{BoundingBox, ClipperError};
use crate::project_slice::perimeters::classic::traversal::PreparedPostClassicTraversal;

use super::object_exclusions::{plate_offset, real_instance_bbox};
use super::{bounding_box_polygon, expand_object_projection, scale_trunc};

pub(super) struct ClearSpec<'a> {
    pub(super) traversal: &'a PreparedPostClassicTraversal,
    pub(super) xy_offset: (f64, f64),
    pub(super) clearance: f64,
    pub(super) printed_objects: &'a [usize],
    pub(super) layer_z: f64,
    pub(super) writer_position: (f64, f64),
    pub(super) by_object: bool,
}

pub(super) fn is_clear_to_x0(spec: &ClearSpec<'_>) -> Result<bool, ClipperError> {
    if !spec.by_object || spec.printed_objects.is_empty() {
        return Ok(true);
    }
    let scale = spec.traversal.scale;
    let offset = plate_offset(spec.xy_offset);
    let last = spec.printed_objects.last().copied();
    let z_target = spec.layer_z as f32;
    let z_low = (spec.layer_z - 0.5) as f32;
    let z_high = (spec.layer_z + 0.5) as f32;
    let ctx_x = scale_trunc(spec.writer_position.0, scale);
    let ctx_y = scale_trunc(spec.writer_position.1, scale);
    let factor = scale.factor();
    let current_x = (ctx_x as f64 - offset.0 / factor).round() as i64;
    let current_y = (ctx_y as f64 - offset.1 / factor).round() as i64;
    for &object_index in spec.printed_objects {
        if Some(object_index) == last {
            continue;
        }
        let (_, group) = spec.traversal.print_object_config(object_index);
        for instance_pos in 0..group.instance_indices.len() {
            let bounds = real_instance_bbox(spec.traversal, object_index, instance_pos, offset);
            let overlaps = {
                let left1 = bounds.min_z as i32;
                let right1 = bounds.max_z as i32;
                let left2 = z_low as i32;
                let right2 = z_high as i32;
                (left1 <= left2 && left2 <= right1) || (left2 <= left1 && left1 <= right2)
            };
            if !overlaps {
                continue;
            }
            let higher = bounds.max_z > f64::from(z_target);
            let rectangle = (bounds.min_x, bounds.min_y, bounds.max_x, bounds.max_y);
            let polygon = bounding_box_polygon(rectangle, scale);
            let Some(polygon) =
                expand_object_projection(&polygon, spec.by_object, higher, spec.clearance, scale)?
            else {
                continue;
            };
            let Some(bbox) = BoundingBox::from_polygon(&polygon) else {
                continue;
            };
            if current_y < bbox.min().y() || current_y > bbox.max().y() {
                continue;
            }
            if bbox.min().x() <= current_x {
                return Ok(false);
            }
        }
    }
    Ok(true)
}
