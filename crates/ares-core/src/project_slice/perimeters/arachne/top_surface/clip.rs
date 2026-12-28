//! Arachne clip_inner_walls_over_top, PerimeterGenerator.cpp:674–764.

use super::{geometry_error, offset, to_polygons};
use crate::{
    SliceError,
    arachne::{ExtrusionJunction, ExtrusionLine},
    geometry::{
        ClipOperation, CoordinateScale, ExPolygon, JoinType, Point, Polygon, Polyline,
        clip_open_path_widths, offset_open_paths,
    },
    project_slice::perimeters::top_wall::TopRegion,
};

type Vertex = (i64, i64, i64);

pub(super) fn inner_walls(
    walls: &mut [Vec<ExtrusionLine>],
    region: &[ExPolygon],
    width: i64,
    scale: CoordinateScale,
) -> Result<Vec<Polygon>, SliceError> {
    let top = TopRegion::new(region, scale);
    let clip = to_polygons(&offset(region, width as f32 / 2.0)?);
    let epsilon_f = scale.scaled_delta(1e-4);
    let epsilon = epsilon_f.round() as i64;
    let mut kept_over_top = Vec::new();
    for level in walls {
        let mut kept = Vec::with_capacity(level.len());
        for line in level.drain(..) {
            if line.junctions.is_empty() {
                continue;
            }
            let centerline = Polyline::new(
                line.junctions
                    .iter()
                    .map(|j| j.point)
                    .collect::<Vec<Point>>(),
            );
            let over = top.over_length(&centerline).map_err(geometry_error)?;
            if over <= 0.0 {
                kept.push(line);
                continue;
            }
            let subject = line
                .junctions
                .iter()
                .map(|j| (j.point.x(), j.point.y(), j.width))
                .collect::<Vec<Vertex>>();
            if over >= length(&subject) - epsilon_f {
                continue;
            }
            let mut pieces = clip_open_path_widths(&subject, &clip, ClipOperation::Difference)
                .map_err(geometry_error)?;
            stitch(&mut pieces, epsilon);
            let remaining = pieces.iter().map(|path| length(path)).sum::<f64>();
            if length(&subject) - remaining < 2.0 * width as f64 {
                let widest = line.junctions.iter().map(|j| j.width).max().unwrap();
                kept_over_top.extend(
                    offset_open_paths(
                        &[line.to_polygon()],
                        widest as f32 / 2.0,
                        JoinType::Square,
                        0.0,
                    )
                    .map_err(geometry_error)?,
                );
                kept.push(line);
                continue;
            }
            kept.extend(
                pieces
                    .into_iter()
                    .filter_map(|path| clipped_line(&line, path, width)),
            );
        }
        *level = kept;
    }
    Ok(kept_over_top)
}

fn clipped_line(line: &ExtrusionLine, path: Vec<Vertex>, width: i64) -> Option<ExtrusionLine> {
    let mut clipped = ExtrusionLine::new(line.inset_index, line.is_odd);
    clipped.junctions = path
        .into_iter()
        .map(|(x, y, w)| ExtrusionJunction::new(Point::new(x, y), w, line.inset_index))
        .collect();
    (clipped.junctions.len() >= 2 && clipped.length() >= width).then_some(clipped)
}

// The open clip can split a closed loop at its first vertex and reverse either piece.
fn stitch(pieces: &mut Vec<Vec<Vertex>>, epsilon: i64) {
    let same = |a: Vertex, b: Vertex| (a.0 - b.0).abs() <= epsilon && (a.1 - b.1).abs() <= epsilon;
    let mut i = 0;
    while i < pieces.len() {
        let mut j = i + 1;
        while j < pieces.len() {
            let (left, right) = pieces.split_at_mut(j);
            let (a, b) = (&mut left[i], &mut right[0]);
            if same(a[0], b[0]) || same(a[0], b[b.len() - 1]) {
                a.reverse();
            }
            if same(a[a.len() - 1], b[b.len() - 1]) {
                b.reverse();
            }
            if same(a[a.len() - 1], b[0]) {
                a.extend_from_slice(&b[1..]);
                pieces.remove(j);
                j = i + 1;
            } else {
                j += 1;
            }
        }
        i += 1;
    }
}

fn length(path: &[Vertex]) -> f64 {
    path.windows(2)
        .map(|pair| {
            let dx = (pair[1].0 - pair[0].0) as f64;
            let dy = (pair[1].1 - pair[0].1) as f64;
            (dx * dx + dy * dy).sqrt()
        })
        .sum()
}
