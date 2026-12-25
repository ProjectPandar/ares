mod cleanup;

pub(crate) use cleanup::remove_sticks_from_polygon;
use cleanup::{clean_expolygon, clean_paths, verify_vertical_lines};

use crate::geometry::{
    ClipperError, CoordinateScale, ExPolygon, JoinType, Point, Polygon,
    offset_expolygon_refs_paths, offset_paths,
};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum IntersectionKind {
    OuterLow,
    OuterHigh,
    InnerLow,
    InnerHigh,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct RationalPosition {
    numerator: i64,
    denominator: u32,
}

impl RationalPosition {
    pub(crate) const fn integer(value: i64) -> Self {
        Self {
            numerator: value,
            denominator: 1,
        }
    }

    fn rounded(self) -> Result<i64, ClipperError> {
        let denominator = i128::from(self.denominator);
        let numerator = i128::from(self.numerator)
            + if self.numerator < 0 {
                -(denominator >> 1)
            } else {
                denominator >> 1
            };
        i64::try_from(numerator / denominator).map_err(|_| ClipperError::CoordinateOutOfRange)
    }

    fn compare(self, other: Self) -> std::cmp::Ordering {
        (i128::from(self.numerator) * i128::from(other.denominator))
            .cmp(&(i128::from(other.numerator) * i128::from(self.denominator)))
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct SegmentIntersection {
    pub(crate) point: Point,
    pub(crate) position: RationalPosition,
    pub(crate) contour_index: usize,
    pub(crate) segment_index: usize,
    pub(crate) kind: IntersectionKind,
    pub(crate) previous: Option<(usize, LinkType, LinkQuality)>,
    pub(crate) next: Option<(usize, LinkType, LinkQuality)>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum LinkType {
    Horizontal,
    Up,
    Down,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum LinkQuality {
    Valid,
    Invalid,
    TooLong,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct SegmentedLine {
    pub(crate) x: i64,
    pub(crate) intersections: Vec<SegmentIntersection>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct OffsetContour {
    pub(crate) polygon: Polygon,
    pub(crate) inner: bool,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct RectilinearSlice {
    pub(crate) source: ExPolygon,
    pub(crate) contours: Vec<OffsetContour>,
    pub(crate) lines: Vec<SegmentedLine>,
}

pub(crate) fn checked_scaled_contour_offset(
    scale: CoordinateScale,
    value: f64,
) -> Result<i64, ClipperError> {
    let scaled = value / scale.factor();
    // Callers narrow to float before ExPolygonWithOffset converts to coord_t
    // (FillRectilinear.cpp:409-415,2772-2777,3718).
    let delta = scaled as f32;
    let min = i64::MIN as f64;
    if !(min..-min).contains(&scaled) || f64::from(delta) >= -min {
        return Err(ClipperError::CoordinateOutOfRange);
    }
    Ok(delta as i64)
}

pub(crate) fn prepare_rectilinear_contours(
    expolygon: &ExPolygon,
    angle: f64,
    outer_offset: i64,
    inner_offset: i64,
) -> Result<RectilinearSlice, ClipperError> {
    let (source, contours) = prepare_contours(expolygon, angle, outer_offset, inner_offset)?;
    Ok(RectilinearSlice {
        source,
        contours,
        lines: Vec::new(),
    })
}

pub(crate) fn populate_vertical_lines(
    slice: &mut RectilinearSlice,
    count: usize,
    x0: i64,
    spacing: i64,
) -> Result<bool, ClipperError> {
    slice.lines = (0..count)
        .map(|index| {
            let delta = i64::try_from(index)
                .ok()
                .and_then(|index| index.checked_mul(spacing))
                .and_then(|delta| x0.checked_add(delta))
                .ok_or(ClipperError::CoordinateOutOfRange)?;
            Ok(SegmentedLine {
                x: delta,
                intersections: Vec::new(),
            })
        })
        .collect::<Result<Vec<_>, _>>()?;
    for (contour_index, contour) in slice.contours.iter().enumerate() {
        let points = contour.polygon.points();
        for segment_index in 0..points.len() {
            let first = points[(segment_index + points.len() - 1) % points.len()];
            let second = points[segment_index];
            if first.x() == second.x() {
                continue;
            }
            let bounds = if first.x() < second.x() {
                (first.x(), second.x())
            } else {
                (second.x(), first.x())
            };
            let range = segment_line_range(bounds, x0, spacing, count);
            if range.is_empty() {
                continue;
            }
            add_segment_intersections(
                &mut slice.lines[range],
                points,
                (contour_index, contour.inner, segment_index),
                (first, second),
            )?;
        }
    }
    for line in &mut slice.lines {
        line.intersections
            .sort_by(|first, second| first.position.compare(second.position));
        remove_overlapping_vertices(line, &slice.contours);
    }
    Ok(verify_vertical_lines(&slice.lines))
}

fn segment_line_range(
    (left, right): (i64, i64),
    x0: i64,
    spacing: i64,
    count: usize,
) -> std::ops::Range<usize> {
    if count == 0 || spacing <= 0 {
        return 0..count;
    }
    let step = i128::from(spacing);
    let origin = i128::from(x0);
    let start = (i128::from(left) - origin + step - 1)
        .div_euclid(step)
        .max(0);
    let end = (i128::from(right) - origin).div_euclid(step) + 1;
    if start >= end || start >= count as i128 {
        return 0..0;
    }
    start as usize..end.min(count as i128) as usize
}

fn add_segment_intersections(
    lines: &mut [SegmentedLine],
    points: &[Point],
    (contour_index, inner, segment_index): (usize, bool, usize),
    (first, second): (Point, Point),
) -> Result<(), ClipperError> {
    let intersection_kind = kind(inner, second.x() > first.x());
    for line in lines {
        if let Some(position) = intersection_position(points, segment_index, first, second, line.x)?
        {
            line.intersections.push(SegmentIntersection {
                point: Point::new(line.x, position.rounded()?),
                position,
                contour_index,
                segment_index,
                kind: intersection_kind,
                previous: None,
                next: None,
            });
        }
    }
    Ok(())
}

fn prepare_contours(
    expolygon: &ExPolygon,
    angle: f64,
    outer_offset: i64,
    inner_offset: i64,
) -> Result<(ExPolygon, Vec<OffsetContour>), ClipperError> {
    let rotated = clean_expolygon(rotate_expolygon(expolygon, angle)?);
    let outer = if outer_offset == 0 {
        let mut polygons = Vec::with_capacity(1 + rotated.holes().len());
        polygons.push(rotated.contour().clone());
        polygons.extend_from_slice(rotated.holes());
        polygons
    } else {
        offset_expolygon_refs_paths(&[&rotated], outer_offset as f32, JoinType::Miter, 3.0)?
    };
    let inner = if inner_offset < 0 {
        let shrink = outer_offset
            .checked_sub(inner_offset)
            .ok_or(ClipperError::CoordinateOutOfRange)?;
        offset_paths(&outer, -(shrink as f32), JoinType::Miter, 3.0)?
    } else {
        Vec::new()
    };
    let minimum_area = 0.01 * (inner_offset as f64).powi(2);
    let outer = clean_paths(outer, minimum_area);
    let inner = clean_paths(inner, minimum_area);
    let mut contours = flatten(outer, false);
    contours.extend(flatten(inner, true));
    Ok((rotated, contours))
}

fn flatten(polygons: Vec<Polygon>, inner: bool) -> Vec<OffsetContour> {
    polygons
        .into_iter()
        .map(|polygon| OffsetContour { polygon, inner })
        .collect()
}

fn rotate_expolygon(expolygon: &ExPolygon, angle: f64) -> Result<ExPolygon, ClipperError> {
    let rotate = |polygon: &Polygon| -> Result<Polygon, ClipperError> {
        Ok(Polygon::new(crate::fill::checked_rotate::rotate_points(
            polygon.points().to_vec(),
            angle,
        )?))
    };
    Ok(ExPolygon::new(
        rotate(expolygon.contour())?,
        expolygon
            .holes()
            .iter()
            .map(rotate)
            .collect::<Result<_, _>>()?,
    ))
}

const fn kind(inner: bool, low: bool) -> IntersectionKind {
    match (inner, low) {
        (false, true) => IntersectionKind::OuterLow,
        (false, false) => IntersectionKind::OuterHigh,
        (true, true) => IntersectionKind::InnerLow,
        (true, false) => IntersectionKind::InnerHigh,
    }
}

fn remove_overlapping_vertices(line: &mut SegmentedLine, contours: &[OffsetContour]) {
    let mut output: Vec<SegmentIntersection> = Vec::with_capacity(line.intersections.len());
    for intersection in line.intersections.iter().copied() {
        let Some(previous) = output.last_mut() else {
            output.push(intersection);
            continue;
        };
        if previous.contour_index != intersection.contour_index
            || !at_segment_vertex(*previous, line.x, contours)
            || !at_segment_vertex(intersection, line.x, contours)
        {
            output.push(intersection);
            continue;
        }
        if previous.point.y() == intersection.point.y() {
            continue;
        }
        if previous.kind == intersection.kind {
            if !matches!(
                intersection.kind,
                IntersectionKind::OuterLow | IntersectionKind::InnerLow
            ) {
                *previous = intersection;
            }
            continue;
        }
        output.push(intersection);
    }
    line.intersections = output;
}

fn at_segment_vertex(
    intersection: SegmentIntersection,
    x: i64,
    contours: &[OffsetContour],
) -> bool {
    let points = contours[intersection.contour_index].polygon.points();
    let previous = (intersection.segment_index + points.len() - 1) % points.len();
    points[previous].x() == x || points[intersection.segment_index].x() == x
}

fn intersection_position(
    points: &[Point],
    segment_index: usize,
    first: Point,
    second: Point,
    x: i64,
) -> Result<Option<RationalPosition>, ClipperError> {
    let (left, right) = if first.x() <= second.x() {
        (first.x(), second.x())
    } else {
        (second.x(), first.x())
    };
    if x < left || x > right || first.x() == second.x() {
        return Ok(None);
    }
    if first.x() == x {
        let previous = points[(segment_index + points.len() - 2) % points.len()];
        return Ok(
            ((previous.x() - first.x()) as i128 * (second.x() - first.x()) as i128 <= 0)
                .then_some(RationalPosition::integer(first.y())),
        );
    }
    if second.x() == x {
        let next = points[(segment_index + 1) % points.len()];
        return Ok(
            ((next.x() - second.x()) as i128 * (first.x() - second.x()) as i128 <= 0)
                .then_some(RationalPosition::integer(second.y())),
        );
    }
    let denominator = (i128::from(second.x()) - i128::from(first.x())).abs();
    let distance = if second.x() > first.x() {
        i128::from(x) - i128::from(first.x())
    } else {
        i128::from(first.x()) - i128::from(x)
    };
    let numerator = distance * (i128::from(second.y()) - i128::from(first.y()))
        + i128::from(first.y()) * denominator;
    Ok(Some(RationalPosition {
        numerator: i64::try_from(numerator).map_err(|_| ClipperError::CoordinateOutOfRange)?,
        denominator: u32::try_from(denominator).map_err(|_| ClipperError::CoordinateOutOfRange)?,
    }))
}
