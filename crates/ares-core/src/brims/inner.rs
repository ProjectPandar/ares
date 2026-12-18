//! Brim.cpp:529-570,678-711: bounded inner-only area and contact retention.
use crate::{
    SliceError,
    geometry::{
        Coord, ExPolygon, JoinType, difference_ex, intersection_ex_refs, offset_expolygons,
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
    if holes.is_empty() {
        return Ok(Vec::new());
    }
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
    if holes.is_empty() {
        return Ok(Vec::new());
    }
    // Brim.cpp:547-558 uses the original paired width and default
    // jtMiter / limit3, independently of the outer brim_width_mod.
    let inset =
        offset_expolygons(holes, -width - gap, JoinType::Miter, 3.0).map_err(geometry_error)?;
    let outer = offset_expolygons(holes, -gap, JoinType::Miter, 3.0).map_err(geometry_error)?;
    let ring = difference_ex(&outer, &inset).map_err(geometry_error)?;
    crate::geometry::intersection_ex(&ring, holes).map_err(geometry_error)
}

#[derive(Clone, Copy)]
struct IntAabb {
    min_x: Coord,
    min_y: Coord,
    max_x: Coord,
    max_y: Coord,
}

impl IntAabb {
    fn from_expolygon(poly: &ExPolygon) -> Option<Self> {
        let first = poly.contour().points().first()?;
        let mut b = Self {
            min_x: first.x(),
            min_y: first.y(),
            max_x: first.x(),
            max_y: first.y(),
        };
        for p in &poly.contour().points()[1..] {
            b.min_x = b.min_x.min(p.x());
            b.min_y = b.min_y.min(p.y());
            b.max_x = b.max_x.max(p.x());
            b.max_y = b.max_y.max(p.y());
        }
        Some(b)
    }

    fn union_slice(polys: &[ExPolygon]) -> Option<Self> {
        let mut iter = polys.iter().filter_map(Self::from_expolygon);
        let mut acc = iter.next()?;
        for b in iter {
            acc.min_x = acc.min_x.min(b.min_x);
            acc.min_y = acc.min_y.min(b.min_y);
            acc.max_x = acc.max_x.max(b.max_x);
            acc.max_y = acc.max_y.max(b.max_y);
        }
        Some(acc)
    }

    #[inline]
    fn overlaps(self, rhs: Self) -> bool {
        self.min_x <= rhs.max_x
            && self.max_x >= rhs.min_x
            && self.min_y <= rhs.max_y
            && self.max_y >= rhs.min_y
    }
}

pub(crate) fn retain_contact(
    area: Vec<ExPolygon>,
    object_islands: &[ExPolygon],
    other_entries: &[&ExPolygon],
    spacing: f32,
    resolution: f64,
) -> Result<Vec<ExPolygon>, SliceError> {
    if area.is_empty() {
        return Ok(Vec::new());
    }
    let area_boxes: Vec<_> = area.iter().map(IntAabb::from_expolygon).collect();
    let object_boxes: Vec<_> = object_islands.iter().map(IntAabb::from_expolygon).collect();
    let other_boxes: Vec<_> = other_entries
        .iter()
        .map(|poly| IntAabb::from_expolygon(poly))
        .collect();
    let mut candidates = Vec::new();
    let mut retained = Vec::with_capacity(area.len());
    for (index, island) in area.iter().enumerate() {
        let expanded = offset_expolygons(
            std::slice::from_ref(island),
            spacing * 2.0,
            JoinType::Round,
            resolution,
        )
        .map_err(geometry_error)?;
        let Some(exp_box) = IntAabb::union_slice(&expanded) else {
            continue;
        };
        let expanded_refs: Vec<_> = expanded.iter().collect();

        candidates.clear();
        for (poly, pbox) in object_islands.iter().zip(&object_boxes) {
            if pbox.is_some_and(|b| exp_box.overlaps(b)) {
                candidates.push(poly);
            }
        }
        if !candidates.is_empty()
            && !intersection_ex_refs(&expanded_refs, &candidates)
                .map_err(geometry_error)?
                .is_empty()
        {
            retained.push(island.clone());
            continue;
        }

        candidates.clear();
        for (sib_idx, (poly, pbox)) in area.iter().zip(&area_boxes).enumerate() {
            if sib_idx != index && pbox.is_some_and(|b| exp_box.overlaps(b)) {
                candidates.push(poly);
            }
        }
        if !candidates.is_empty()
            && !intersection_ex_refs(&expanded_refs, &candidates)
                .map_err(geometry_error)?
                .is_empty()
        {
            retained.push(island.clone());
            continue;
        }

        candidates.clear();
        for (&poly, pbox) in other_entries.iter().zip(&other_boxes) {
            if pbox.is_some_and(|b| exp_box.overlaps(b)) {
                candidates.push(poly);
            }
        }
        if !candidates.is_empty()
            && !intersection_ex_refs(&expanded_refs, &candidates)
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
