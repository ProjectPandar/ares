use super::*;

pub(crate) fn offset_paths(
    paths: &[Polygon],
    delta: f32,
    kind: JoinType,
    limit: f64,
) -> Result<Vec<Polygon>, ClipperError> {
    let output: c2::Paths64 = closed(
        prepare(paths, delta, c2::EndType::Polygon),
        delta,
        kind,
        limit,
    );
    Ok(backend::polygons(&output))
}
pub(crate) fn offset_raw_expolygon_paths(
    paths: &[crate::geometry::ExPolygon],
    delta: f32,
    kind: JoinType,
    limit: f64,
) -> Result<Vec<Polygon>, ClipperError> {
    let output: c2::Paths64 = closed(
        prepare_expolygons(paths, delta, c2::EndType::Polygon),
        delta,
        kind,
        limit,
    );
    Ok(backend::polygons(&output))
}
pub(crate) fn offset_paths_tree(
    paths: &[Polygon],
    delta: f32,
    kind: JoinType,
    limit: f64,
) -> Result<PolyTree, ClipperError> {
    Ok(PolyTree::new(closed(
        prepare(paths, delta, c2::EndType::Polygon),
        delta,
        kind,
        limit,
    )))
}
// ClipperUtils.cpp:582–598: the single-polygon overload preserves CW orientation.
pub(crate) fn raw_offset_paths(
    paths: &[Polygon],
    delta: f32,
    kind: JoinType,
    limit: f64,
) -> Result<Vec<Polygon>, ClipperError> {
    let mut output = Vec::new();
    let shortest = (f64::from(delta) * 0.005).abs();
    with_offset(delta, kind, limit, 0.0, |co| {
        let mut single = Vec::new();
        for polygon in paths {
            let mut prepared = Vec::with_capacity(1);
            if !append_path(
                &mut prepared,
                polygon.points(),
                shortest,
                c2::EndType::Polygon,
            ) {
                continue;
            }
            let area = c2::area(&prepared[0]);
            if area == 0.0 && delta < 0.0 {
                continue;
            }
            co.clear();
            co.add_paths(prepared, join(kind), c2::EndType::Polygon);
            co.execute(
                f64::from(if area < 0.0 { -delta } else { delta }),
                &mut single,
            );
            output.extend(backend::polygons(&single));
        }
    });
    Ok(output)
}
pub(crate) fn offset_open_paths(
    paths: &[Polygon],
    delta: f32,
    kind: JoinType,
    limit: f64,
) -> Result<Vec<Polygon>, ClipperError> {
    offset_lines(paths, delta, kind, limit, (c2::EndType::Butt, 0.0))
}
// ClipperUtils.cpp:c2_offset_lines, including round cap tolerance.
pub(crate) fn offset_lines(
    paths: &[Polygon],
    delta: f32,
    kind: JoinType,
    limit: f64,
    (end, cap): (c2::EndType, f64),
) -> Result<Vec<Polygon>, ClipperError> {
    if end == c2::EndType::Polygon {
        return offset_paths(paths, delta, kind, limit);
    }
    let paths = prepare(paths, delta, end);
    let mut output = Vec::new();
    with_offset(delta, kind, limit, cap, |co| {
        co.add_paths(paths, join(kind), end);
        co.execute(f64::from(delta), &mut output);
    });
    Ok(backend::polygons(&output))
}
