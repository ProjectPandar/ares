//! Print.cpp:2728-2778: a fresh filament budget for each group hull.

use super::*;

pub(super) struct LoopParameters<'a> {
    pub(super) loops_count: usize,
    pub(super) scaled_spacing: f32,
    pub(super) arc_tolerance: f64,
    pub(super) minimum_filament: f64,
    pub(super) e_per_path_mm: &'a [f64],
    pub(super) scale: CoordinateScale,
}

pub(super) fn make_loops(
    hull: &Polygon,
    distance: &mut f32,
    parameters: LoopParameters<'_>,
) -> Result<Vec<Vec<Point>>, SliceError> {
    let LoopParameters {
        loops_count,
        scaled_spacing,
        arc_tolerance,
        minimum_filament,
        e_per_path_mm,
        scale,
    } = parameters;
    let mut extruded_filament = vec![0.0; e_per_path_mm.len()];
    let mut extruder = 0;
    let mut remaining = loops_count;
    let mut group_loops = Vec::with_capacity(loops_count);
    while remaining > 0 {
        *distance += scaled_spacing;
        let offset = offset_paths(
            std::slice::from_ref(hull),
            distance.abs(),
            JoinType::Round,
            arc_tolerance,
        )
        .map_err(|_| SliceError::InvalidInput("skirt offset failed".into()))?;
        let Some(loop_polygon) = offset.first() else {
            break;
        };
        let tolerance = checked_scale(scale, 0.05)? as f64;
        let Some(simplified) = simplify_skirt_loop(loop_polygon, tolerance)? else {
            break;
        };
        if minimum_filament > 0.0 {
            extruded_filament[extruder] +=
                closed_length(&simplified) * scale.factor() * e_per_path_mm[extruder];
            let below_minimum = extruded_filament[extruder] < minimum_filament;
            remaining += usize::from(below_minimum && remaining == 1);
            if !below_minimum && extruder + 1 < e_per_path_mm.len() {
                extruder += 1;
            }
        }
        group_loops.push(simplified);
        remaining -= 1;
    }
    Ok(group_loops)
}

fn simplify_skirt_loop(
    polygon: &Polygon,
    tolerance: f64,
) -> Result<Option<Vec<Point>>, SliceError> {
    let polygons =
        crate::geometry::simplification::polygons_simplify(vec![polygon.clone()], tolerance)
            .map_err(|_| SliceError::InvalidInput("skirt offset failed".into()))?;
    Ok(polygons
        .first()
        .map(|polygon| polygon.points().to_vec())
        .filter(|points| points.len() >= 3))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn skirt_loop_is_clipper_simplified() {
        let bowtie = Polygon::new(vec![
            Point::new(0, 0),
            Point::new(10, 10),
            Point::new(10, 0),
            Point::new(0, 10),
        ]);
        let simplified = simplify_skirt_loop(&bowtie, 0.0).unwrap().unwrap();
        assert_ne!(simplified.len(), 4);
    }
}
