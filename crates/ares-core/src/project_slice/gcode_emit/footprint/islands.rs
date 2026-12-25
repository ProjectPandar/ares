//! `Print.cpp:2995–3017::first_layer_islands` and `Brim.cpp:918–924`.
use super::super::layers::Schedule;
use crate::{
    SliceError,
    geometry::{ClipperError, CoordinateScale, ExPolygon, Point},
    project_slice::{
        extrusion_coverage::support_by_spacing,
        perimeters::classic::traversal::PreparedPostClassicTraversal,
        support_material::InstalledSupportLayer,
    },
};

pub(in crate::project_slice::gcode_emit) struct FirstLayerIslands {
    pub(in crate::project_slice::gcode_emit) plate: Vec<Point>,
    pub(in crate::project_slice::gcode_emit) support_spacing: Vec<Vec<Point>>,
}

impl FirstLayerIslands {
    pub(in crate::project_slice::gcode_emit) fn collect(
        traversal: &PreparedPostClassicTraversal,
        support: &[Vec<InstalledSupportLayer>],
        schedule: &Schedule,
    ) -> Result<Self, SliceError> {
        let mut plate = Vec::new();
        let mut support_spacing = Vec::new();
        let scale = traversal.scale;
        for (index, object) in traversal.objects.iter().enumerate() {
            let mut local = object
                .slices(0)
                .into_iter()
                .flatten()
                .flat_map(|polygon| polygon.contour().points().iter().copied())
                .collect::<Vec<_>>();
            if let Some(lowest) = schedule
                .belt_brim
                .get(index)
                .and_then(Option::as_ref)
                .and_then(|brim| brim.prologue.first())
            {
                local.extend(
                    lowest
                        .areas
                        .iter()
                        .flat_map(|area| area.contour().points().iter().copied()),
                );
            }
            let first = support[index].first();
            let spacing = first
                .map(|first| coverage(first, 0.0, scale))
                .transpose()
                .map_err(geometry_error)?
                .unwrap_or_default();
            if let Some(first) = first {
                local.extend(support_islands(first, scale).map_err(geometry_error)?);
            }
            for copy in &schedule.instances[index] {
                plate.extend(
                    local
                        .iter()
                        .map(|p| Point::new(p.x() + copy.shift.x(), p.y() + copy.shift.y())),
                );
            }
            support_spacing.push(spacing);
        }
        Ok(Self {
            plate,
            support_spacing,
        })
    }
}

fn support_islands(
    layer: &InstalledSupportLayer,
    scale: CoordinateScale,
) -> Result<Vec<Point>, ClipperError> {
    if layer.inner_tree {
        Ok(layer
            .slices
            .iter()
            .flat_map(|polygon| polygon.contour().points().iter().copied())
            .collect())
    } else {
        coverage(layer, (1e-4 / scale.factor()) as f32, scale)
    }
}

fn coverage(
    layer: &InstalledSupportLayer,
    epsilon: f32,
    scale: CoordinateScale,
) -> Result<Vec<Point>, ClipperError> {
    Ok(support_by_spacing(&layer.support_fills, epsilon, scale)?
        .iter()
        .flat_map(|polygon| polygon.points().iter().copied())
        .collect())
}

fn geometry_error(error: ClipperError) -> SliceError {
    SliceError::InvalidInput(format!("first-layer support coverage: {error:?}"))
}

/// `Brim.cpp:642-665`: support contours that the brim must avoid. Tree
/// support uses its first-layer slice contours (`lslices`, `:649-659`),
/// inner-normal support uses the spacing coverage of its fills (`:643-646`).
pub(in crate::project_slice::gcode_emit) fn support_no_brim(
    inner_tree: bool,
    layer: &InstalledSupportLayer,
    scale: CoordinateScale,
) -> Result<Vec<ExPolygon>, ClipperError> {
    match inner_tree {
        true => Ok(layer
            .slices
            .iter()
            .map(|polygon| ExPolygon::new(polygon.contour().clone(), Vec::new()))
            .collect()),
        false => {
            // `ExtrusionEntity.cpp:75-84` buffers by spacing/2 + the
            // caller-scaled SCALED_EPSILON (= scaled 1e-4, 100 units at
            // factor 1e6), not a millimetre value.
            let epsilon = (1e-4 * scale.factor()) as f32;
            Ok(support_by_spacing(&layer.support_fills, epsilon, scale)?
                .into_iter()
                .map(|polygon| ExPolygon::new(polygon, Vec::new()))
                .collect())
        }
    }
}
