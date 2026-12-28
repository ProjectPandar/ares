//! GCode::belt_cut_at_band_edges, in scaled slicing coordinates.

use super::super::belt_bands::BeltBands;
use super::{EmitState, LayerGeometry, PathProperties, arc, emit_piece};
use crate::geometry::CoordinateScale;

type Point = (i64, i64);
pub(super) type PathRequest<'a> = (PathProperties<'a>, Option<f64>, bool, WipeMode);
pub(super) type PieceEmission<'a> = (PathProperties<'a>, Option<f64>, bool, &'a [f64], WipeMode);

struct Piece {
    points: Vec<Point>,
    uncut_lengths: Vec<f64>,
}

#[derive(Clone, Copy, Eq, PartialEq)]
pub(in crate::project_slice::gcode_emit::motion) enum WipeMode {
    Discard,
    ReplaceState,
    AppendLoop,
}

pub(super) fn populate_gcode_points(
    local_points: &[(f64, f64)],
    processed: Option<&[super::super::overhang::ProcessedPoint]>,
    state: &mut EmitState,
) -> Vec<(f64, f64)> {
    let precision = state.precision();
    let mut points = std::mem::take(&mut state.path_scratch.points);
    points.clear();
    if let Some(proc_points) = processed {
        points.extend(proc_points.iter().map(|point| {
            (
                precision.quantize_xyz(point.x + state.origin.0 - state.extruder_offset.0),
                precision.quantize_xyz(point.y + state.origin.1 - state.extruder_offset.1),
            )
        }));
    } else {
        points.extend(local_points.iter().map(|&(x, y)| {
            (
                x + state.origin.0 - state.extruder_offset.0,
                y + state.origin.1 - state.extruder_offset.1,
            )
        }));
    }
    points
}

pub(super) fn record_wipe(local_points: &[(f64, f64)], wipe_mode: WipeMode, state: &mut EmitState) {
    if !state.options.wipe {
        return;
    }
    match wipe_mode {
        WipeMode::Discard => {}
        WipeMode::ReplaceState => {
            state.wipe_path.clear();
            state
                .wipe_path
                .extend(local_points.iter().rev().map(|&(x, y)| arc::Point { x, y }));
        }
        WipeMode::AppendLoop => {
            if let Some(&(x, y)) = local_points.first() {
                let first = arc::Point { x, y };
                let skip = usize::from(state.path_scratch.loop_wipe.last() == Some(&first));
                state.path_scratch.loop_wipe.extend(
                    local_points
                        .iter()
                        .skip(skip)
                        .map(|&(x, y)| arc::Point { x, y }),
                );
            }
        }
    }
}

pub(super) fn emit(
    output: &mut Vec<u8>,
    mut points: Vec<Point>,
    (properties, speed, no_extrusion, wipe_mode): PathRequest<'_>,
    geometry: LayerGeometry<'_>,
    (bands, state): (BeltBands, &mut EmitState),
) -> Result<(), crate::SliceError> {
    // `Polyline3::clip_end` (`Polyline.cpp:692-735`) projects the clipped tail
    // onto the fitted arc before `GCode::belt_cut_at_band_edges` (`GCode.cpp:9226`).
    if properties.end_clip > 0.0 && !properties.fitting.is_empty() {
        project_clipped_arc_end(&mut points, properties.fitting, geometry.scale);
    }
    let properties = PathProperties {
        end_clip: 0.,
        ..properties
    };
    let pieces = split(
        &points,
        bands,
        (geometry.scale, properties.width),
        state.options.slow_down_layers,
    );
    if pieces.len() < 2 {
        state.belt_piece = Some(classify(&points, bands, (geometry.scale, properties.width)));
        let result = emit_piece(
            output,
            &points,
            (properties, speed, no_extrusion, &[], wipe_mode),
            geometry,
            state,
        );
        state.belt_piece = None;
        points.clear();
        state.path_scratch.scaled_points = points;
        return result;
    }
    for Piece {
        points: piece_points,
        uncut_lengths,
    } in pieces
    {
        state.belt_piece = Some(classify(
            &piece_points,
            bands,
            (geometry.scale, properties.width),
        ));
        let result = emit_piece(
            output,
            &piece_points,
            (
                properties,
                speed,
                no_extrusion,
                &uncut_lengths,
                WipeMode::Discard,
            ),
            geometry,
            state,
        );
        state.belt_piece = None;
        result?;
    }
    if state.options.wipe {
        match wipe_mode {
            WipeMode::Discard => {}
            WipeMode::ReplaceState => {
                state.wipe_path.clear();
                state
                    .wipe_path
                    .extend(points.iter().rev().map(|&(x, y)| arc::Point {
                        x: geometry.scale.unscale(x),
                        y: geometry.scale.unscale(y),
                    }));
            }
            WipeMode::AppendLoop => {
                if let Some(&(fx, fy)) = points.first() {
                    let first = arc::Point {
                        x: geometry.scale.unscale(fx),
                        y: geometry.scale.unscale(fy),
                    };
                    let skip = usize::from(state.path_scratch.loop_wipe.last() == Some(&first));
                    state
                        .path_scratch
                        .loop_wipe
                        .extend(points.iter().skip(skip).map(|&(x, y)| arc::Point {
                            x: geometry.scale.unscale(x),
                            y: geometry.scale.unscale(y),
                        }));
                }
            }
        }
    }
    points.clear();
    state.path_scratch.scaled_points = points;
    Ok(())
}

fn project_clipped_arc_end(
    points: &mut [Point],
    fitting: &[crate::project_slice::perimeters::classic::materialize::FittedMove],
    scale: CoordinateScale,
) {
    let mut local_points = points
        .iter()
        .map(|&(x, y)| (scale.unscale(x), scale.unscale(y)))
        .collect::<Vec<_>>();
    let pre_projected = local_points.last().copied();
    let mut fitting = fitting.to_vec();
    arc::clip_fitting_end(&mut local_points, &mut fitting, scale);
    if let Some(&projected) = local_points.last()
        && Some(projected) != pre_projected
        && let Some(last) = points.last_mut()
    {
        *last = (
            (projected.0 / scale.factor()).round() as i64,
            (projected.1 / scale.factor()).round() as i64,
        );
    }
}

fn classify(
    points: &[Point],
    bands: BeltBands,
    (scale, width): (CoordinateScale, f32),
) -> (bool, usize) {
    let (lo, hi) = points
        .iter()
        .fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), &p| {
            let h = bands.height(p, scale, width);
            (lo.min(h), hi.max(h))
        });
    let first = bands.is_first(hi);
    (
        first,
        if first {
            0
        } else {
            bands.index(0.5 * (lo + hi)).max(1)
        },
    )
}

fn split(
    points: &[Point],
    bands: BeltBands,
    (scale, width): (CoordinateScale, f32),
    slowdown_layers: u32,
) -> Vec<Piece> {
    let band_of = |h| {
        if bands.is_first(h) {
            0
        } else {
            bands.index(h).clamp(1, slowdown_layers.max(1) as usize)
        }
    };
    let band_top = |k| {
        if k == 0 {
            bands.first
        } else {
            (k + 1) as f64 * bands.thickness()
        }
    };
    let mut pieces = Vec::new();
    let mut current = Piece {
        points: vec![points[0]],
        uncut_lengths: Vec::new(),
    };
    let mut prev_h = bands.height(points[0], scale, width);
    let mut prev_band = band_of(prev_h);
    for pair in points.windows(2) {
        let [a, b] = [pair[0], pair[1]];
        let h = bands.height(b, scale, width);
        let band = band_of(h);
        let dx = (b.0 - a.0) as f64;
        let dy = (b.1 - a.1) as f64;
        let length = (dx * dx + dy * dy).sqrt() * scale.factor();
        while prev_band != band {
            let edge = if band > prev_band {
                prev_band += 1;
                band_top(prev_band - 1)
            } else {
                prev_band -= 1;
                band_top(prev_band)
            };
            let t = ((edge - prev_h) / (h - prev_h)).clamp(0., 1.);
            // GCode.cpp constructs a Point3 here; Point.hpp rounds each coordinate.
            let cut = (
                (a.0 as f64 + t * dx).round() as i64,
                (a.1 as f64 + t * dy).round() as i64,
            );
            current.push(cut, length);
            let next = Piece {
                points: vec![cut],
                uncut_lengths: Vec::new(),
            };
            if current.points.len() > 1 {
                pieces.push(std::mem::replace(&mut current, next));
            } else {
                current = next;
            }
        }
        current.push(b, length);
        prev_h = h;
    }
    if !pieces.is_empty() && current.points.len() > 1 {
        pieces.push(current);
    }
    pieces
}

impl Piece {
    fn push(&mut self, point: Point, uncut: f64) {
        if self.points.last() != Some(&point) {
            self.points.push(point);
            self.uncut_lengths.push(uncut);
        }
    }
}
