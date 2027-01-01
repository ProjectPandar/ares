use crate::{
    SliceError,
    geometry::{self, JoinType, offset_expolygons},
    project_slice::support_material::overhangs::overlaps,
};

use super::super::brim_geometry_error;

pub(super) struct PositiveVolume {
    pub(super) source_volume_index: usize,
    pub(super) first_layer: Vec<geometry::ExPolygon>,
    pub(super) expanded_layers: Vec<Vec<geometry::ExPolygon>>,
    pub(super) layer_bboxes: Vec<Option<geometry::BoundingBox>>,
}

pub(super) fn positive_volume(
    source_volume_index: usize,
    layers: &[Vec<geometry::ExPolygon>],
    resolution: f64,
    offset: f32,
    expand_all: bool,
) -> Result<PositiveVolume, SliceError> {
    let mut first_layer = layers.first().cloned().unwrap_or_default();
    for expolygon in &mut first_layer {
        expolygon.douglas_peucker(resolution);
    }
    let (expanded_layers, layer_bboxes) = if expand_all {
        let expand = |layer: &Vec<geometry::ExPolygon>| -> Result<
            (Vec<geometry::ExPolygon>, Option<geometry::BoundingBox>),
            SliceError,
        > {
            let mut simplified = layer.clone();
            for expolygon in &mut simplified {
                expolygon.douglas_peucker(resolution);
            }
            let expanded = offset_expolygons(&simplified, offset, JoinType::Miter, 3.0)
                .map_err(brim_geometry_error)?;
            let bbox = geometry::BoundingBox::from_expolygons(&expanded);
            Ok((expanded, bbox))
        };
        #[cfg(all(
            feature = "parallel",
            any(not(target_arch = "wasm32"), feature = "wasm-threads")
        ))]
        let processed: Vec<_> = if layers.len() > 1 {
            use rayon::prelude::*;
            layers
                .par_iter()
                .map(expand)
                .collect::<Result<Vec<_>, _>>()?
        } else {
            layers.iter().map(expand).collect::<Result<Vec<_>, _>>()?
        };
        #[cfg(not(all(
            feature = "parallel",
            any(not(target_arch = "wasm32"), feature = "wasm-threads")
        )))]
        let processed: Vec<_> = layers.iter().map(expand).collect::<Result<Vec<_>, _>>()?;
        processed.into_iter().unzip()
    } else {
        (Vec::new(), Vec::new())
    };
    Ok(PositiveVolume {
        source_volume_index,
        first_layer,
        expanded_layers,
        layer_bboxes,
    })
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
    overlaps(
        &left.expanded_layers[left_index],
        &right.expanded_layers[right_index],
    )
    .map_err(brim_geometry_error)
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
