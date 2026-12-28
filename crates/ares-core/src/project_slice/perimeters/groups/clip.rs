//! `runs_outside` and `remove_extrusions_over` (`Layer.cpp:329-398` in v2.5.5).

use super::super::{
    classic::{
        entity_collections::{ExtrusionEntity, ExtrusionEntityCollection, ExtrusionMultiPath},
        gap_extrusion::GapFillEntity,
        materialize::{ExtrusionPath, Polyline3},
    },
    layer_region::PreparedLayerRegionPerimeterObject,
    types::PostPerimeterInputPrintObject,
};
use crate::{
    CancelToken, SliceError,
    geometry::{
        ClipperError, CoordinateScale, Point, Polygon, Polyline, difference_open_polylines,
    },
    parallel::par_for_each_mut_try,
};

const EPSILON_MM: f64 = 1e-4;

pub(in crate::project_slice::perimeters) fn apply(
    source: &PostPerimeterInputPrintObject,
    output: &mut PreparedLayerRegionPerimeterObject,
    scale: CoordinateScale,
) -> Result<(), SliceError> {
    let scaled_epsilon = scale.scaled_delta(EPSILON_MM);
    let mut areas: Vec<Option<Vec<Polygon>>> = vec![None; output.records.len()];
    for group in &source.groups {
        if group.clipped.is_empty() {
            continue;
        }
        let slot = source.region_layer_record_index(group.owner);
        let mut area = Vec::new();
        for expolygon in &group.clipped {
            area.push(expolygon.contour().clone());
            area.extend(expolygon.holes().iter().cloned());
        }
        areas[slot] = Some(area);
    }
    let cancel = CancelToken::new();
    par_for_each_mut_try(&mut output.records, &cancel, |slot, record| {
        let (Some(record), Some(area)) = (record, &areas[slot]) else {
            return Ok(());
        };
        remove_from_perimeters(&mut record.perimeters, area, scale, scaled_epsilon)
            .map_err(geometry_error)?;
        remove_from_gaps(&mut record.thin_fills, area, scale, scaled_epsilon)
            .map_err(geometry_error)?;
        Ok(())
    })
}

fn remove_from_perimeters(
    perimeters: &mut Vec<ExtrusionEntityCollection>,
    area: &[Polygon],
    scale: CoordinateScale,
    scaled_epsilon: f64,
) -> Result<(), ClipperError> {
    let old = std::mem::take(perimeters);
    for mut collection in old {
        let entities = std::mem::take(&mut collection.entities);
        for entity in entities {
            collection
                .entities
                .extend(clip_entity(entity, area, scale, scaled_epsilon)?);
        }
        if !collection.entities.is_empty() {
            perimeters.push(collection);
        }
    }
    Ok(())
}

fn remove_from_gaps(
    gaps: &mut Vec<GapFillEntity>,
    area: &[Polygon],
    scale: CoordinateScale,
    scaled_epsilon: f64,
) -> Result<(), ClipperError> {
    let old = std::mem::take(gaps);
    for entity in old {
        match entity {
            GapFillEntity::Path(path) => match clip_runs(
                std::slice::from_ref(&path),
                area,
                scale,
                scaled_epsilon,
                false,
            )? {
                None => gaps.push(GapFillEntity::Path(path)),
                Some(runs) => gaps.extend(build_gap_entities(runs)),
            },
            GapFillEntity::Loop(paths) => {
                match clip_runs(&paths, area, scale, scaled_epsilon, true)? {
                    None => gaps.push(GapFillEntity::Loop(paths)),
                    Some(runs) => gaps.extend(build_gap_entities(runs)),
                }
            }
            GapFillEntity::MultiPath(paths) => {
                match clip_runs(&paths, area, scale, scaled_epsilon, false)? {
                    None => gaps.push(GapFillEntity::MultiPath(paths)),
                    Some(runs) => gaps.extend(build_gap_entities(runs)),
                }
            }
        }
    }
    Ok(())
}

fn build_gap_entities(runs: Vec<Vec<ExtrusionPath>>) -> Vec<GapFillEntity> {
    runs.into_iter()
        .map(|mut run| {
            if run.len() == 1 {
                GapFillEntity::Path(run.pop().unwrap())
            } else {
                GapFillEntity::MultiPath(run)
            }
        })
        .collect()
}

fn clip_entity(
    entity: ExtrusionEntity,
    area: &[Polygon],
    scale: CoordinateScale,
    scaled_epsilon: f64,
) -> Result<Vec<ExtrusionEntity>, ClipperError> {
    match entity {
        ExtrusionEntity::Loop(ordered) => {
            let inset = ordered.inset_idx;
            match clip_runs(
                &ordered.extrusion_loop.paths,
                area,
                scale,
                scaled_epsilon,
                true,
            )? {
                None => Ok(vec![ExtrusionEntity::Loop(ordered)]),
                Some(runs) => Ok(build_entities(runs, inset)),
            }
        }
        ExtrusionEntity::MultiPath(multi) => {
            let inset = multi.inset_idx;
            match clip_runs(&multi.paths, area, scale, scaled_epsilon, false)? {
                None => Ok(vec![ExtrusionEntity::MultiPath(multi)]),
                Some(runs) => Ok(build_entities(runs, inset)),
            }
        }
        ExtrusionEntity::Path(path) => {
            let inset = path.inset_idx;
            match clip_runs(
                std::slice::from_ref(&path),
                area,
                scale,
                scaled_epsilon,
                false,
            )? {
                None => Ok(vec![ExtrusionEntity::Path(path)]),
                Some(runs) => Ok(build_entities(runs, inset)),
            }
        }
    }
}

fn build_entities(runs: Vec<Vec<ExtrusionPath>>, inset: i32) -> Vec<ExtrusionEntity> {
    let mut output = Vec::new();
    for mut run in runs {
        if run.len() == 1 {
            let mut path = run.pop().unwrap();
            path.inset_idx = inset;
            output.push(ExtrusionEntity::Path(path));
        } else {
            output.push(ExtrusionEntity::MultiPath(ExtrusionMultiPath {
                paths: run,
                inset_idx: inset,
            }));
        }
    }
    output
}

fn clip_runs(
    paths: &[ExtrusionPath],
    area: &[Polygon],
    scale: CoordinateScale,
    scaled_epsilon: f64,
    is_loop: bool,
) -> Result<Option<Vec<Vec<ExtrusionPath>>>, ClipperError> {
    let original_length: f64 = paths.iter().map(path_length).sum();
    let mut runs: Vec<Vec<ExtrusionPath>> = Vec::new();
    let mut length = 0.0;
    for path in paths {
        let polyline = path_xy(path);
        for run in runs_outside(&polyline, area, scaled_epsilon)? {
            length += run.length();
            let mut clipped = path.clone();
            clipped.polyline = Polyline3::from_xy(run, Vec::new());
            let continues = runs.last().is_some_and(|last| {
                let previous = last.last().unwrap().polyline.points.last().unwrap();
                let next = clipped.polyline.points[0];
                previous.x == next.x && previous.y == next.y
            });
            if continues {
                runs.last_mut().unwrap().push(clipped);
            } else {
                runs.push(vec![clipped]);
            }
        }
    }
    if paths.is_empty() || (length - original_length).abs() < scaled_epsilon {
        return Ok(None);
    }
    if is_loop && runs.len() > 1 {
        let last = runs
            .last()
            .unwrap()
            .last()
            .unwrap()
            .polyline
            .points
            .last()
            .unwrap();
        let first = runs.first().unwrap().first().unwrap().polyline.points[0];
        if last.x == first.x && last.y == first.y {
            let front = runs.remove(0);
            runs.last_mut().unwrap().extend(front);
            let back = runs.pop().unwrap();
            runs.insert(0, back);
        }
    }
    let mut kept = Vec::new();
    for run in runs {
        let run_length: f64 = run.iter().map(path_length).sum();
        let min_length = f64::from(run[0].width) / scale.factor();
        if run_length <= min_length {
            continue;
        }
        kept.push(run);
    }
    Ok(Some(kept))
}

fn runs_outside(
    polyline: &Polyline,
    area: &[Polygon],
    scaled_epsilon: f64,
) -> Result<Vec<Polyline>, ClipperError> {
    let whole = difference_open_polylines(std::slice::from_ref(polyline), area)?;
    if whole.is_empty()
        || (whole.iter().map(Polyline::length).sum::<f64>() - polyline.length()).abs()
            < scaled_epsilon
    {
        return Ok(if whole.is_empty() {
            Vec::new()
        } else {
            vec![polyline.clone()]
        });
    }
    let points = polyline.points();
    let mut runs: Vec<Polyline> = Vec::new();
    for index in 1..points.len() {
        let a = points[index - 1];
        let b = points[index];
        let dir = [(b.x() - a.x()) as f64, (b.y() - a.y()) as f64];
        let segment = Polyline::new(vec![a, b]);
        let mut pieces = difference_open_polylines(std::slice::from_ref(&segment), area)?;
        for piece in &mut pieces {
            let piece_points = piece.points();
            let first = piece_points[0];
            let last = *piece_points.last().unwrap();
            let dot =
                dir[0] * (last.x() - first.x()) as f64 + dir[1] * (last.y() - first.y()) as f64;
            if dot < 0.0 {
                piece.reverse();
            }
        }
        pieces.sort_by(|left, right| {
            let left_first = left.points()[0];
            let right_first = right.points()[0];
            let left_dot =
                dir[0] * (left_first.x() - a.x()) as f64 + dir[1] * (left_first.y() - a.y()) as f64;
            let right_dot = dir[0] * (right_first.x() - a.x()) as f64
                + dir[1] * (right_first.y() - a.y()) as f64;
            left_dot.total_cmp(&right_dot)
        });
        for piece in pieces {
            append_piece(&mut runs, piece);
        }
    }
    Ok(runs)
}

fn append_piece(runs: &mut Vec<Polyline>, piece: Polyline) {
    let Some(run) = runs
        .last_mut()
        .filter(|last| last.points().last() == piece.points().first())
    else {
        runs.push(piece);
        return;
    };
    let last_point = *piece.points().last().unwrap();
    if run.points().last() != Some(&last_point) {
        run.append_points(std::iter::once(last_point));
    }
}

fn path_xy(path: &ExtrusionPath) -> Polyline {
    Polyline::new(
        path.polyline
            .points
            .iter()
            .map(|point| Point::new(point.x, point.y))
            .collect(),
    )
}

fn path_length(path: &ExtrusionPath) -> f64 {
    path_xy(path).length()
}

fn geometry_error(error: ClipperError) -> SliceError {
    SliceError::InvalidInput(format!("perimeter bridge clipping geometry: {error:?}"))
}
