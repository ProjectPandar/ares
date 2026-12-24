use crate::{SliceError, geometry};

use super::super::brim_geometry_error;

pub(super) struct PositiveVolume {
    pub(super) source_volume_index: usize,
    pub(super) first_layer: Vec<geometry::ExPolygon>,
    pub(super) expanded_layers: Vec<Vec<geometry::ExPolygon>>,
    pub(super) layer_bboxes: Vec<Option<geometry::BoundingBox>>,
}

fn layers_overlap(
    left: &PositiveVolume,
    left_index: usize,
    right: &PositiveVolume,
    right_index: usize,
) -> Result<bool, SliceError> {
    let (Some(left_bbox), Some(right_bbox)) = (
        left.layer_bboxes[left_index],
        right.layer_bboxes[right_index],
    ) else {
        return Ok(false);
    };
    if !left_bbox.overlap(right_bbox) {
        return Ok(false);
    }
    Ok(!geometry::intersection_ex(
        &left.expanded_layers[left_index],
        &right.expanded_layers[right_index],
    )
    .map_err(brim_geometry_error)?
    .is_empty())
}

pub(super) fn volumes_intersect(
    left: &PositiveVolume,
    right: &PositiveVolume,
) -> Result<bool, SliceError> {
    // PrintObjectSlice.cpp:557-577 doesVolumeIntersect: all layers plus
    // adjacent layer indices, with equal layer counts.
    if left.source_volume_index == right.source_volume_index {
        return Ok(true);
    }
    if left.expanded_layers.len() != right.expanded_layers.len() {
        return Ok(false);
    }
    for i in 0..left.expanded_layers.len() {
        if layers_overlap(left, i, right, i)?
            || (i + 1 < right.expanded_layers.len() && layers_overlap(left, i, right, i + 1)?)
            || (i > 0 && layers_overlap(left, i, right, i - 1)?)
        {
            return Ok(true);
        }
    }
    Ok(false)
}
