//! Classic closed loops over top fill, PerimeterGenerator.cpp:1746–1784.

use super::{
    super::types::ClassicPreludeRecord,
    types::{LoopBuckets, TopBands},
};
use crate::{
    SliceError,
    geometry::{
        ClipperError, CoordinateScale, ExPolygon, JoinType, Polygon, difference_polygons_ex,
        difference_polygons_paths, offset_paths,
    },
    project_slice::perimeters::top_wall::TopRegion,
};

pub(super) fn reduce(
    loops: &mut LoopBuckets,
    region: &[ExPolygon],
    prelude: &ClassicPreludeRecord,
    scale: CoordinateScale,
) -> Result<TopBands, SliceError> {
    let top = TopRegion::new(region, scale);
    let clip = region
        .iter()
        .flat_map(|p| std::iter::once(p.contour()).chain(p.holes()))
        .cloned()
        .collect::<Vec<_>>();
    let tolerance = 2.0 * prelude.perimeter_width as f64;
    let epsilon = scale.scaled_delta(1e-4);
    let mut kept = Vec::new();
    let mut dropped = Vec::new();
    for walls in loops
        .contours
        .iter_mut()
        .zip(&mut loops.holes)
        .skip(1)
        .flat_map(|(contours, holes)| [contours, holes])
    {
        let mut retain = Vec::with_capacity(walls.len());
        for wall in walls.drain(..) {
            let polygon = &wall.polygon;
            let centerline = polygon.split_at_first_point();
            let over = top.over_length(&centerline).map_err(geometry_error)?;
            if over <= 0.0 {
                retain.push(wall);
            } else if over < centerline.length() - epsilon && over < tolerance {
                kept.extend(band(polygon, prelude.perimeter_spacing)?);
                retain.push(wall);
            } else {
                dropped.extend(band(polygon, prelude.perimeter_spacing)?);
            }
        }
        *walls = retain;
    }
    let reclaimed = if dropped.is_empty() {
        Vec::new()
    } else {
        difference_polygons_ex(&dropped, &clip).map_err(geometry_error)?
    };
    Ok(TopBands { kept, reclaimed })
}

fn band(polygon: &Polygon, spacing: i64) -> Result<Vec<Polygon>, SliceError> {
    let mut centerline = polygon.clone();
    if !centerline.is_counter_clockwise() {
        centerline.reverse();
    }
    let half = spacing as f32 / 2.0;
    let offset = |d| {
        offset_paths(std::slice::from_ref(&centerline), d, JoinType::Miter, 3.0)
            .map_err(geometry_error)
    };
    difference_polygons_paths(&offset(half)?, &offset(-half)?).map_err(geometry_error)
}

fn geometry_error(error: ClipperError) -> SliceError {
    SliceError::InvalidInput(format!("Classic top wall reduction failed: {error:?}"))
}
