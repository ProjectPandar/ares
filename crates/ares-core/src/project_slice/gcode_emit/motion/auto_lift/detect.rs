//! `PrintObject::detect_overhangs_for_lift` (`PrintObject.cpp:930–960`).

use super::Layer;
use crate::geometry::{
    BoundingBox, ClipperError, CoordinateScale, ExPolygon, JoinType, difference_ex,
    offset_expolygons, offset2_ex,
};
use crate::parallel::par_range_map_ordered_try;
use crate::project_slice::layers::PlannedPrintObject;
use crate::{CancelToken, SliceError};

fn detect_layer(
    slices: &[Vec<ExPolygon>],
    index: usize,
    raft: usize,
    (overlap, opening): (f32, f32),
) -> Result<Vec<ExPolygon>, ClipperError> {
    if index <= raft {
        return Ok(Vec::new());
    }
    let lower = offset_expolygons(&slices[index - 1], overlap, JoinType::Miter, 3.0)?;
    let overhangs = difference_ex(&slices[index], &lower)?;
    offset2_ex(&overhangs, -opening, opening, JoinType::Miter, 3.0)
}

fn parameters(
    plan: &PlannedPrintObject,
    line_width: f64,
    scale: CoordinateScale,
) -> (usize, (f32, f32)) {
    let overlap = (line_width * f64::from(0.3_f32)) as f32;
    let overlap = (f64::from(overlap) / scale.factor()) as f32;
    let opening = (f64::from(0.1_f32) * (line_width / scale.factor())) as f32;
    let raft =
        plan.slicing_parameters.base_raft_layers + plan.slicing_parameters.interface_raft_layers;
    (raft, (overlap, opening))
}

pub(super) fn expolygons(
    slices: &[Vec<ExPolygon>],
    plan: &PlannedPrintObject,
    (line_width, scale): (f64, CoordinateScale),
    cancel: &CancelToken,
    error: fn(ClipperError) -> SliceError,
) -> Result<Vec<Vec<ExPolygon>>, SliceError> {
    let (raft, deltas) = parameters(plan, line_width, scale);
    par_range_map_ordered_try(plan.layers.len(), cancel, |index| {
        detect_layer(slices, index, raft, deltas).map_err(error)
    })
}

pub(super) fn layers(
    slices: &[Vec<ExPolygon>],
    plan: &PlannedPrintObject,
    (line_width, scale): (f64, CoordinateScale),
    cancel: &CancelToken,
    error: fn(ClipperError) -> SliceError,
) -> Result<Vec<Layer>, SliceError> {
    let (raft, deltas) = parameters(plan, line_width, scale);
    par_range_map_ordered_try(plan.layers.len(), cancel, |index| {
        let detected = detect_layer(slices, index, raft, deltas).map_err(error)?;
        let mut polygons = Vec::new();
        let mut overhangs = Vec::with_capacity(detected.len());
        for expolygon in detected {
            let start = polygons.len();
            let bounds = BoundingBox::from_expolygon(&expolygon);
            let (contour, holes) = expolygon.into_parts();
            polygons.push(contour);
            polygons.extend(holes);
            if let Some(bounds) = bounds {
                overhangs.push((bounds, start..polygons.len()));
            }
        }
        Ok(Layer {
            print_z: plan.layers[index].print_z,
            bounds: BoundingBox::from_polygons(&polygons),
            polygons,
            overhangs,
        })
    })
}
