use crate::geometry::{
    BoundingBox, ClipperError, ExPolygon, Point, Polygon, clip_clipper_polygons_with_subject_bbox,
};

pub(super) type Aabb = [i64; 4];

pub(super) struct ZoneSet {
    pub(super) zone: Aabb,
    pub(super) unsupported: Vec<Polygon>,
    pub(super) boxes: Vec<Aabb>,
    pub(super) overall: Aabb,
}

pub(super) fn collect_zone_sets(
    zones: Vec<Aabb>,
    build_zone: impl Fn(Aabb) -> Result<Option<ZoneSet>, ClipperError> + Sync + Send,
) -> Result<Vec<ZoneSet>, ClipperError> {
    #[cfg(all(feature = "parallel", not(target_arch = "wasm32")))]
    if zones.len() > 1 {
        use rayon::prelude::*;
        let raw: Vec<Result<Option<ZoneSet>, ClipperError>> =
            zones.into_par_iter().map(build_zone).collect();
        let mut out = Vec::with_capacity(raw.len());
        for item in raw {
            if let Some(set) = item? {
                out.push(set);
            }
        }
        return Ok(out);
    }
    let mut out = Vec::with_capacity(zones.len());
    for zone in zones {
        if let Some(set) = build_zone(zone)? {
            out.push(set);
        }
    }
    Ok(out)
}

pub(super) fn polygon_aabb(polygon: &Polygon) -> Option<Aabb> {
    let points = polygon.points();
    let first = *points.first()?;
    let (mut min_x, mut min_y, mut max_x, mut max_y) = (first.x(), first.y(), first.x(), first.y());
    for &point in &points[1..] {
        min_x = min_x.min(point.x());
        min_y = min_y.min(point.y());
        max_x = max_x.max(point.x());
        max_y = max_y.max(point.y());
    }
    Some([min_x, min_y, max_x, max_y])
}

#[inline]
pub(super) fn aabb_overlaps(a: Aabb, b: Aabb) -> bool {
    a[0] <= b[2] && a[2] >= b[0] && a[1] <= b[3] && a[3] >= b[1]
}

#[inline]
pub(super) fn inflate_aabb(b: Aabb, margin: i64) -> Aabb {
    [
        b[0].saturating_sub(margin),
        b[1].saturating_sub(margin),
        b[2].saturating_add(margin),
        b[3].saturating_add(margin),
    ]
}

#[inline]
pub(super) fn union_aabb(a: Aabb, b: Aabb) -> Aabb {
    [
        a[0].min(b[0]),
        a[1].min(b[1]),
        a[2].max(b[2]),
        a[3].max(b[3]),
    ]
}

#[inline]
pub(super) fn to_bbox(b: Aabb) -> BoundingBox {
    BoundingBox::new(Point::new(b[0], b[1]), Point::new(b[2], b[3]))
}

pub(super) fn merge_overlapping_aabbs(mut boxes: Vec<Aabb>) -> Vec<Aabb> {
    while merge_pass(&mut boxes) {}
    boxes
}

fn merge_pass(boxes: &mut Vec<Aabb>) -> bool {
    let mut merged_any = false;
    let mut i = 0;
    while i < boxes.len() {
        let mut j = i + 1;
        while j < boxes.len() {
            if aabb_overlaps(boxes[i], boxes[j]) {
                boxes[i] = union_aabb(boxes[i], boxes[j]);
                boxes.swap_remove(j);
                merged_any = true;
            } else {
                j += 1;
            }
        }
        i += 1;
    }
    merged_any
}

pub(super) fn select_clip_zones(padded_boxes: Vec<Aabb>, overall: Aabb) -> Vec<Aabb> {
    let merged = merge_overlapping_aabbs(padded_boxes);
    if merged.len() <= 1 {
        return vec![overall];
    }
    let area = |b: Aabb| (b[2] - b[0]).max(0) as f64 * (b[3] - b[1]).max(0) as f64;
    let sum_area: f64 = merged.iter().copied().map(area).sum();
    let overall_area = area(overall);
    if overall_area > 0.0 && sum_area < 0.75 * overall_area {
        merged
    } else {
        vec![overall]
    }
}

pub(super) fn append_clipped_expolygon(
    output: &mut Vec<Polygon>,
    expolygon: &ExPolygon,
    zone: Aabb,
) {
    let Some(contour_box) = polygon_aabb(expolygon.contour()) else {
        return;
    };
    if !aabb_overlaps(contour_box, zone) {
        return;
    }
    let bbox = to_bbox(zone);
    output.extend(clip_clipper_polygons_with_subject_bbox(
        std::slice::from_ref(expolygon.contour()),
        bbox,
    ));
    for hole in expolygon.holes() {
        if polygon_aabb(hole).is_some_and(|hb| aabb_overlaps(hb, zone)) {
            output.extend(clip_clipper_polygons_with_subject_bbox(
                std::slice::from_ref(hole),
                bbox,
            ));
        }
    }
}

pub(super) fn collect_local_unsupported(
    output: &mut Vec<Polygon>,
    src_box: Aabb,
    unsupported_overall: Aabb,
    unsupported: &[Polygon],
    unsupported_boxes: &[Aabb],
) {
    output.clear();
    if !aabb_overlaps(src_box, unsupported_overall) {
        return;
    }
    for (polygon, &ubox) in unsupported.iter().zip(unsupported_boxes) {
        if aabb_overlaps(src_box, ubox) {
            output.push(polygon.clone());
        }
    }
}
