use crate::geometry::Polygon;

pub(super) type Aabb = [i64; 4];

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
pub(super) fn union_aabb(a: Aabb, b: Aabb) -> Aabb {
    [
        a[0].min(b[0]),
        a[1].min(b[1]),
        a[2].max(b[2]),
        a[3].max(b[3]),
    ]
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
