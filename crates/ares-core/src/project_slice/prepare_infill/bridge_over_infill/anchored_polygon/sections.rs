use crate::geometry::{Line, LineDistanceTree, Point, Polygon, fixed_gcc_sort_by};

use super::BridgeSampling;

pub(super) fn build_sections(
    bridged_area: &[Polygon],
    anchors: &[Line],
    (area_bounds, (anchor_min_y, anchor_max_y)): ((Point, Point), (i64, i64)),
    sampling: BridgeSampling,
    anchor_overlap: i64,
) -> Vec<Vec<Line>> {
    let vertical_lines = vertical_lines(
        area_bounds.0.x(),
        area_bounds.1.x(),
        (anchor_min_y, anchor_max_y),
        sampling,
    );
    let area_lines = bridged_area
        .iter()
        .flat_map(Polygon::lines)
        .collect::<Vec<_>>();
    let area_tree = LineDistanceTree::new(&area_lines);
    let anchor_tree = (!anchors.is_empty()).then(|| LineDistanceTree::new(anchors));

    vertical_lines
        .into_iter()
        .map(|vertical| {
            prepare_sections(
                &area_tree,
                anchor_tree.as_ref(),
                vertical,
                sampling.width,
                anchor_overlap,
            )
        })
        .collect()
}

fn prepare_sections(
    area_tree: &LineDistanceTree<'_>,
    anchor_tree: Option<&LineDistanceTree<'_>>,
    vertical: Line,
    width: i64,
    anchor_overlap: i64,
) -> Vec<Line> {
    let area_hits = area_tree.intersections_sorted(vertical);
    let mut sections = adjacent_sections(&area_hits, |point| area_tree.outside(point) < 0);
    if !sections.is_empty()
        && let Some(anchor_tree) = anchor_tree
    {
        let anchor_hits = anchor_tree.intersections_sorted(vertical);
        for section in &mut sections {
            extend_to_anchors(section, &anchor_hits, width, anchor_overlap);
        }
    }
    order_sections(&mut sections);
    sections
}

fn adjacent_sections(
    hits: &[(Point, usize)],
    mut is_inside: impl FnMut(Point) -> bool,
) -> Vec<Line> {
    hits.windows(2)
        .filter(|pair| is_inside(midpoint(pair[0].0, pair[1].0)))
        .map(|pair| Line::new(pair[0].0, pair[1].0))
        .collect()
}

fn order_sections(sections: &mut Vec<Line>) {
    merge_overlapping(sections);
    sections.retain(|section| section.a != section.b);
    sort_sections(sections);
}

fn sort_sections(sections: &mut [Line]) {
    // PrintObject.cpp:3657-3661: match Linux libstdc++ `std::sort`.
    fixed_gcc_sort_by(sections, |left, right| {
        left != right && left.a.y() < right.b.y()
    });
}

fn midpoint(left: Point, right: Point) -> Point {
    Point::new((left.x() + right.x()) / 2, (left.y() + right.y()) / 2)
}

fn extend_to_anchors(section: &mut Line, anchors: &[(Point, usize)], width: i64, overlap: i64) {
    if let Some((anchor, _)) = anchors
        .iter()
        .rev()
        .find(|(anchor, _)| section.a.y() + overlap > anchor.y())
    {
        section.a = Point::new(
            anchor.x(),
            (anchor.y() as f64 - width as f64 * (0.5 + 0.5)) as i64,
        );
    }
    if let Some((anchor, _)) = anchors
        .iter()
        .find(|(anchor, _)| section.b.y() - overlap < anchor.y())
    {
        section.b = Point::new(
            anchor.x(),
            (anchor.y() as f64 + width as f64 * (0.5 + 0.5)) as i64,
        );
    }
}

fn merge_overlapping(sections: &mut [Line]) {
    for index in 0..sections.len().saturating_sub(1) {
        let (before, after) = sections.split_at_mut(index + 1);
        let left = &mut before[index];
        let right = &mut after[0];
        if segments_overlap(left.a.y(), left.b.y(), right.a.y(), right.b.y()) {
            right.a = if left.a.y() < right.a.y() {
                left.a
            } else {
                right.a
            };
            right.b = if left.b.y() < right.b.y() {
                right.b
            } else {
                left.b
            };
            left.a = left.b;
        }
    }
}

fn segments_overlap(a_low: i64, a_high: i64, b_low: i64, b_high: i64) -> bool {
    (a_low >= b_low && a_low <= b_high)
        || (a_high >= b_low && a_high <= b_high)
        || (b_low >= a_low && b_low <= a_high)
        || (b_high >= a_low && b_high <= a_high)
}

fn vertical_lines(
    min_x: i64,
    max_x: i64,
    (anchor_min_y, anchor_max_y): (i64, i64),
    sampling: BridgeSampling,
) -> Vec<Line> {
    let count = ((max_x - min_x + sampling.step - 1) / sampling.step) as usize;
    (0..count)
        .map(|index| {
            let x = (min_x as f64 + (index as f64 + 0.5) * sampling.step as f64) as i64;
            Line::new(
                Point::new(x, anchor_min_y - sampling.spacing),
                Point::new(x, anchor_max_y + sampling.spacing),
            )
        })
        .collect()
}

pub(super) fn polygon_bounds(polygons: &[Polygon]) -> (Point, Point) {
    point_bounds(
        polygons
            .iter()
            .flat_map(|polygon| polygon.points().iter().copied()),
    )
}

fn point_bounds(mut points: impl Iterator<Item = Point>) -> (Point, Point) {
    let first = points.next().expect("trusted geometry is nonempty");
    points.fold((first, first), |(minimum, maximum), point| {
        (
            Point::new(minimum.x().min(point.x()), minimum.y().min(point.y())),
            Point::new(maximum.x().max(point.x()), maximum.y().max(point.y())),
        )
    })
}
