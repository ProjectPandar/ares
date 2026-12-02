//! Concentric thick-polyline generation (`FillConcentric.cpp`): wraps the
//! Arachne wall toolpath generator with the two source concentric variants
//! (standard vs. internal) sharing explicit geometry and mode inputs.

use crate::{
    ProcessSurfaceFillOrder, SliceError,
    arachne::wall_toolpaths::{RawWallToolPathConfig, generate},
    geometry::{CoordinateScale, ExPolygon, JoinType, ThickPolyline, offset_expolygon},
};

use super::geometry_error;

pub(super) fn generate_thick_polylines(
    expolygon: ExPolygon,
    spacing: i64,
    layer_height: f64,
    minimum_nozzle_diameter: f64,
    scale: CoordinateScale,
) -> Result<Vec<(ThickPolyline, bool)>, SliceError> {
    generate_with_mode(
        expolygon,
        spacing,
        layer_height,
        minimum_nozzle_diameter,
        (scale, None),
    )
}

pub(in crate::project_slice::fill_entities) fn generate_standard_thick_polylines(
    expolygon: ExPolygon,
    spacing: i64,
    layer_height: f64,
    minimum_nozzle_diameter: f64,
    (scale, order): (CoordinateScale, ProcessSurfaceFillOrder),
) -> Result<Vec<(ThickPolyline, bool)>, SliceError> {
    generate_with_mode(
        expolygon,
        spacing,
        layer_height,
        minimum_nozzle_diameter,
        (scale, Some(order)),
    )
}

fn generate_with_mode(
    expolygon: ExPolygon,
    spacing: i64,
    layer_height: f64,
    minimum_nozzle_diameter: f64,
    (scale, order): (CoordinateScale, Option<ProcessSurfaceFillOrder>),
) -> Result<Vec<(ThickPolyline, bool)>, SliceError> {
    let standard = order.is_some();
    let (contour, holes) = expolygon.into_parts();
    let (minimum_x, maximum_x, minimum_y, maximum_y) = contour.points().iter().fold(
        (i64::MAX, i64::MIN, i64::MAX, i64::MIN),
        |(minimum_x, maximum_x, minimum_y, maximum_y), point| {
            (
                minimum_x.min(point.x()),
                maximum_x.max(point.x()),
                minimum_y.min(point.y()),
                maximum_y.max(point.y()),
            )
        },
    );
    let loops_count =
        usize::try_from((maximum_x - minimum_x).max(maximum_y - minimum_y) / spacing + 1).unwrap();
    let polygons = if standard {
        let source = ExPolygon::new(contour, holes);
        offset_expolygon(&source, (0.5 * spacing as f64) as f32, JoinType::Miter, 3.0)
            .map_err(geometry_error)?
            .into_iter()
            .flat_map(|expolygon| {
                let (contour, holes) = expolygon.into_parts();
                std::iter::once(contour).chain(holes)
            })
            .collect()
    } else {
        let mut polygons = Vec::with_capacity(1 + holes.len());
        polygons.push(contour);
        polygons.extend(holes);
        polygons
    };
    let config = RawWallToolPathConfig {
        outer_spacing: spacing,
        inner_spacing: spacing,
        inset_count: loops_count,
        outer_wall_inset: 0,
        layer_height,
        min_bead_width: scale.checked_scale(0.85 * minimum_nozzle_diameter).unwrap(),
        min_feature_size: scale.checked_scale(0.25 * minimum_nozzle_diameter).unwrap(),
        transition_length: scale
            .checked_scale(if standard {
                minimum_nozzle_diameter
            } else {
                0.4
            })
            .unwrap(),
        transitioning_angle: f64::from((std::f32::consts::PI * 10.0_f32) / 180.0_f32),
        transition_filter_deviation: scale.checked_scale(0.25 * minimum_nozzle_diameter).unwrap(),
        wall_distribution_count: 1,
        // Explicit common WallToolPaths default; upstream fill constructors
        // leave this field unset (ARD-0069's initialized reference convention).
        min_length_factor: 0.5,
        wall_maximum_resolution: scale.checked_scale(0.5).unwrap(),
        wall_maximum_deviation: scale.checked_scale(0.025).unwrap(),
        is_top_or_bottom_layer: false,
        coordinate_scale: scale,
    };
    let generated = generate(&polygons, config).map_err(|error| {
        SliceError::InvalidInput(format!("concentric Arachne generation failed: {error:?}"))
    })?;
    let lines = generated
        .toolpaths
        .into_iter()
        .flatten()
        .filter(|line| line.junctions.len() >= 2);
    if let Some(order @ (ProcessSurfaceFillOrder::Inward | ProcessSurfaceFillOrder::Outward)) =
        order
    {
        let mut lines: Vec<_> = lines.collect();
        // FillConcentric.cpp:156–165 preserves source order for equal insets.
        if order == ProcessSurfaceFillOrder::Outward {
            lines.sort_by_key(|line| std::cmp::Reverse(line.inset_index));
        } else {
            lines.sort_by_key(|line| line.inset_index);
        }
        return Ok(lines
            .into_iter()
            .map(|line| (line.to_thick_polyline(), line.is_closed))
            .collect());
    }
    Ok(lines
        .map(|line| (line.to_thick_polyline(), line.is_closed))
        .collect())
}
