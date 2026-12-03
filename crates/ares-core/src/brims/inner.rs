//! Brim.cpp:529-570,678-711: bounded inner-only area and contact retention.
use crate::{
    SliceError,
    geometry::{
        ExPolygon, JoinType, difference_ex, intersection_ex, intersection_ex_refs,
        offset_expolygons,
    },
};

pub(crate) struct InnerArea {
    pub(crate) area: Vec<ExPolygon>,
    pub(crate) forbidden: Vec<ExPolygon>,
}

pub(crate) fn area(
    source: &[ExPolygon],
    gap: f32,
    width: f32,
    spacing: f32,
    resolution: f64,
) -> Result<InnerArea, SliceError> {
    let mut area = Vec::new();
    let mut forbidden = Vec::new();
    for polygon in source {
        let holes = reversed_holes(polygon);
        area.extend(hole_area(&holes, gap, width)?);
        forbidden.extend(no_outer_contour_mask(polygon, &holes, spacing)?);
    }
    let object_islands =
        offset_expolygons(source, gap, JoinType::Round, resolution).map_err(geometry_error)?;
    forbidden.extend(object_islands);
    Ok(InnerArea { area, forbidden })
}

pub(crate) fn reversed_holes(polygon: &ExPolygon) -> Vec<ExPolygon> {
    polygon
        .holes()
        .iter()
        .map(|hole| {
            let mut reversed = hole.clone();
            reversed.reverse();
            ExPolygon::new(reversed, Vec::new())
        })
        .collect()
}

pub(crate) fn no_inner_hole_strip(
    holes: &[ExPolygon],
    spacing: f32,
) -> Result<Vec<ExPolygon>, SliceError> {
    // Brim.cpp:611: no_brim_offset is one brim spacing; offset_ex defaults to Miter3.
    let inset = offset_expolygons(holes, -spacing, JoinType::Miter, 3.0).map_err(geometry_error)?;
    difference_ex(holes, &inset).map_err(geometry_error)
}

pub(crate) fn no_outer_contour_mask(
    polygon: &ExPolygon,
    holes: &[ExPolygon],
    spacing: f32,
) -> Result<Vec<ExPolygon>, SliceError> {
    // Brim.cpp:613-614 expands the contour at the same spacing and excludes its holes.
    let contour = ExPolygon::new(polygon.contour().clone(), Vec::new());
    let expanded =
        offset_expolygons(&[contour], spacing, JoinType::Miter, 3.0).map_err(geometry_error)?;
    difference_ex(&expanded, holes).map_err(geometry_error)
}

pub(crate) fn hole_area(
    holes: &[ExPolygon],
    gap: f32,
    width: f32,
) -> Result<Vec<ExPolygon>, SliceError> {
    // Brim.cpp:547-558 uses the original paired width and default
    // jtMiter / limit3, independently of the outer brim_width_mod.
    let inset =
        offset_expolygons(holes, -width - gap, JoinType::Miter, 3.0).map_err(geometry_error)?;
    let outer = offset_expolygons(holes, -gap, JoinType::Miter, 3.0).map_err(geometry_error)?;
    let ring = difference_ex(&outer, &inset).map_err(geometry_error)?;
    intersection_ex(&ring, holes).map_err(geometry_error)
}

pub(crate) fn retain_contact(
    area: Vec<ExPolygon>,
    object_islands: &[ExPolygon],
    other_entries: &[&ExPolygon],
    spacing: f32,
    resolution: f64,
) -> Result<Vec<ExPolygon>, SliceError> {
    let mut retained = Vec::new();
    for (index, island) in area.iter().enumerate() {
        let expanded = offset_expolygons(
            std::slice::from_ref(island),
            spacing * 2.0,
            JoinType::Round,
            resolution,
        )
        .map_err(geometry_error)?;
        if !intersection_ex(&expanded, object_islands)
            .map_err(geometry_error)?
            .is_empty()
        {
            retained.push(island.clone());
            continue;
        }
        let siblings: Vec<_> = area[..index].iter().chain(&area[index + 1..]).collect();
        let expanded: Vec<_> = expanded.iter().collect();
        if !intersection_ex_refs(&expanded, &siblings)
            .map_err(geometry_error)?
            .is_empty()
            || !intersection_ex_refs(&expanded, other_entries)
                .map_err(geometry_error)?
                .is_empty()
        {
            retained.push(island.clone());
        }
    }
    Ok(retained)
}

fn geometry_error(_: crate::geometry::ClipperError) -> SliceError {
    SliceError::InvalidInput("brim generation failed".into())
}
