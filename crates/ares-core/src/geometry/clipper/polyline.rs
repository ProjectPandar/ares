// ClipperUtils.cpp:1036–1118: open clipping and closed-path recombination.
use super::{ClipOperation, ClipperError, backend};
use crate::geometry::{ExPolygon, Polygon, Polyline};

pub(crate) fn intersection_pl(
    subject: &[Polygon],
    clip: &[Polygon],
) -> Result<Vec<Polyline>, ClipperError> {
    closed(subject, clip, ClipOperation::Intersection)
}
pub(crate) fn diff_pl(
    subject: &[Polygon],
    clip: &[Polygon],
) -> Result<Vec<Polyline>, ClipperError> {
    closed(subject, clip, ClipOperation::Difference)
}
pub(crate) fn difference_open_polylines(
    subject: &[Polyline],
    clip: &[Polygon],
) -> Result<Vec<Polyline>, ClipperError> {
    backend::clip_open(subject, clip, ClipOperation::Difference)
}
pub(crate) fn intersection_open_polylines(
    subject: &[Polyline],
    clip: &[Polygon],
) -> Result<Vec<Polyline>, ClipperError> {
    backend::clip_open(subject, clip, ClipOperation::Intersection)
}
pub(crate) fn intersection_open_polylines_ex(
    subject: &[Polyline],
    clip: &[ExPolygon],
) -> Result<Vec<Polyline>, ClipperError> {
    backend::clip_open(subject, clip, ClipOperation::Intersection)
}
pub(crate) fn open_polyline_inside_expolygon(
    subject: &Polyline,
    clip: &ExPolygon,
) -> Result<bool, ClipperError> {
    let sub_pts = subject.points();
    let Some(&first_sub) = sub_pts.first() else {
        return Ok(true);
    };
    let (mut s_min_x, mut s_max_x) = (first_sub.x(), first_sub.x());
    let (mut s_min_y, mut s_max_y) = (first_sub.y(), first_sub.y());
    for pt in &sub_pts[1..] {
        let (x, y) = (pt.x(), pt.y());
        s_min_x = s_min_x.min(x);
        s_max_x = s_max_x.max(x);
        s_min_y = s_min_y.min(y);
        s_max_y = s_max_y.max(y);
    }
    if s_min_x == s_max_x && s_min_y == s_max_y {
        return Ok(true);
    }
    let clip_pts = clip.contour().points();
    let Some(&first_clip) = clip_pts.first() else {
        if clip.holes().is_empty() {
            return Ok(false);
        }
        return Ok(backend::clip_open(
            std::slice::from_ref(subject),
            std::slice::from_ref(clip),
            ClipOperation::Difference,
        )?
        .is_empty());
    };
    let (mut c_min_x, mut c_max_x) = (first_clip.x(), first_clip.x());
    let (mut c_min_y, mut c_max_y) = (first_clip.y(), first_clip.y());
    for pt in &clip_pts[1..] {
        let (x, y) = (pt.x(), pt.y());
        c_min_x = c_min_x.min(x);
        c_max_x = c_max_x.max(x);
        c_min_y = c_min_y.min(y);
        c_max_y = c_max_y.max(y);
    }
    if s_min_x < c_min_x || s_max_x > c_max_x || s_min_y < c_min_y || s_max_y > c_max_y {
        return Ok(false);
    }
    Ok(backend::clip_open(
        std::slice::from_ref(subject),
        std::slice::from_ref(clip),
        ClipOperation::Difference,
    )?
    .is_empty())
}
fn closed(
    subject: &[Polygon],
    clip: &[Polygon],
    kind: ClipOperation,
) -> Result<Vec<Polyline>, ClipperError> {
    let mut result = backend::clip_closed_as_open(subject, clip, kind)?;
    recombine_polylines(&mut result);
    Ok(result)
}

pub(crate) fn recombine_polylines(polylines: &mut Vec<Polyline>) {
    let mut i = 0;
    while i < polylines.len() {
        let mut j = i + 1;
        while j < polylines.len() {
            let i_front = polylines[i].front().expect("Clipper output is valid");
            let i_back = polylines[i].back().expect("Clipper output is valid");
            let j_front = polylines[j].front().expect("Clipper output is valid");
            let j_back = polylines[j].back().expect("Clipper output is valid");

            let branch = if i_back == j_front {
                Some((false, false))
            } else if i_front == j_back {
                Some((true, false))
            } else if i_front == j_front {
                Some((true, true))
            } else if i_back == j_back {
                Some((false, true))
            } else {
                None
            };

            let Some((prepend, reverse)) = branch else {
                j += 1;
                continue;
            };
            if reverse {
                polylines[j].reverse();
            }
            let mut joining = polylines.remove(j).into_points();
            let current =
                std::mem::replace(&mut polylines[i], Polyline::new(Vec::new())).into_points();
            let points = if prepend {
                joining.pop();
                joining.extend(current);
                joining
            } else {
                let mut points = current;
                points.extend_from_slice(&joining[1..]);
                points
            };
            polylines[i] = Polyline::new(points);
        }
        i += 1;
    }
}
