//! Curled-perimeter estimation (`SupportSpotsGenerator.cpp:141-196`).
//!
//! `estimate_object` ports `PrintObject::estimate_curled_extrusions`'
//! per-object pass (`PrintObject.cpp:897-913`): one layer at a time, each
//! external-perimeter entity's ORIGINAL ordered points are annotated, and
//! per segment the distance to the nearest previous-layer line signed
//! through the lower layer's slices plus the endpoint curvature feed
//! `estimate_curled_up_height`; segments above the tolerance become the
//! layer's curled lines. Layer N's estimation consumes layer N−1's lines
//! with their chained heights — the same layer chaining as
//! `estimate_malformations`. The pass runs in `curl_estimation` BEFORE
//! path simplification and seam placement (`Print.cpp:2303/2393` before
//! `:2571`; `GCode.cpp:5752-5775`), so inputs are the original entities.

mod annotate;
mod geometry;

use crate::geometry::{CoordinateScale, ExPolygon, FloatLineDistanceTree, Line, LineDistanceTree};

pub(in crate::project_slice) use geometry::artificial_distance;

use annotate::annotate;
use geometry::{curvatures_for_needed, estimate_curled_up_height, signed_distance};

/// One external entity's concatenated `collect_points` output with its
/// region's nominal `frExternalPerimeter` flow width.
pub(in crate::project_slice) type ExternalEntityPoints = (Vec<(f64, f64)>, f32);

const CURLING_TOLERANCE_LIMIT: f32 = 0.1;
const MALFORMATION_LOW_FACTOR: f32 = 0.2;
const MALFORMATION_HIGH_FACTOR: f32 = 1.1;

/// One curled segment above the tolerance, stored in scaled-int
/// coordinates (`Point::new_scale` — `ExtrusionProcessor.hpp:381`-
/// `416` compares against the scaled `CurledLine` endpoints). The stored
/// form of upstream `Layer::curled_lines`.
#[derive(Clone, Copy, Debug)]
pub struct CurledLine {
    x0: i64,
    y0: i64,
    x1: i64,
    y1: i64,
    curled_height: f32,
}

impl CurledLine {
    /// Start and end XY in object-local integer coordinates.
    pub fn endpoints(&self) -> [[i64; 2]; 2] {
        [[self.x0, self.y0], [self.x1, self.y1]]
    }

    /// Estimated curl height in millimeters.
    pub fn curled_height(&self) -> f32 {
        self.curled_height
    }
}

/// One layer's estimation input — the external-perimeter entities of
/// `estimate_malformations`' `layer_region->perimeters.flatten()` pass.
pub(in crate::project_slice) struct CurlEstimate<'a> {
    /// Each external entity's concatenated sub-path points
    /// (`collect_points`, `ExtrusionEntity.hpp:507-512,431-435`) in
    /// unscaled millimetres, with the region's nominal
    /// `frExternalPerimeter` flow width (`get_flow_width`,
    /// `SupportSpotsGenerator.cpp:92`).
    pub(in crate::project_slice) entities: Vec<ExternalEntityPoints>,
    /// The physical layer's height (`l->height`).
    pub(in crate::project_slice) height: f32,
    /// Optional prebuilt lower-layer `lslices` distance tree.
    pub(in crate::project_slice) lower_boundary: Option<&'a LineDistanceTree<'a>>,
    /// Lazy lower-layer `lslices` (`to_unscaled_linesf(l->lower_layer->lslices)`),
    /// materialized only when at least one segment falls inside the
    /// `(0.2·w, 1.1·w)` malformation band where sign affects curl height.
    pub(in crate::project_slice) lower_slices: Option<&'a [ExPolygon]>,
}

#[derive(Clone, Copy)]
struct EvaluatedSeg {
    ax: f64,
    ay: f64,
    bx: f64,
    by: f64,
    width: f32,
    signed_distance: f32,
    avg_curvature: f32,
    prev_hit: u32,
}

/// Per-object curled-lines estimation, one `Vec<CurledLine>` per layer —
/// the stored `Layer::curled_lines` consumed one layer later by the
/// overhang artificial distance (`ExtrusionProcessor.hpp:296-308`).
pub(in crate::project_slice) fn estimate_object(
    scale: CoordinateScale,
    layers: &[CurlEstimate<'_>],
) -> Vec<Vec<CurledLine>> {
    if layers.is_empty() {
        return Vec::new();
    }

    // Stage 1: Sequential `annotate` + `FloatLineDistanceTree<f32>` per layer.
    // `annotate` depends only on the previous layer's segment geometry, never
    // on `curled_height`.
    let mut layer_sequences: Vec<Vec<ExternalEntityPoints>> = Vec::with_capacity(layers.len());
    let mut trees: Vec<FloatLineDistanceTree<f32>> =
        Vec::with_capacity(layers.len().saturating_sub(1));
    let mut annotated_scratch: Vec<(f64, f64)> = Vec::new();
    for (layer_idx, layer) in layers.iter().enumerate() {
        let prev_tree = layer_idx.checked_sub(1).map(|prev| &trees[prev]);
        let build_tree = layer_idx + 1 < layers.len();
        let mut sequences = Vec::with_capacity(layer.entities.len());
        let mut tree_lines = Vec::new();
        for (points, width) in &layer.entities {
            if points.len() < 2 {
                continue;
            }
            let sequence = annotate(points, *width, prev_tree, &mut annotated_scratch);
            if build_tree {
                push_tree_lines(&sequence, &mut tree_lines);
            }
            sequences.push((sequence, *width));
        }
        if build_tree {
            trees.push(FloatLineDistanceTree::new(tree_lines));
        }
        layer_sequences.push(sequences);
    }

    // Stage 2: Parallel per-layer distance, boundary-sign, and curvature
    // evaluation (all completely independent of chained `curled_height`).
    let eval_one = |layer_idx: usize| -> Vec<EvaluatedSeg> {
        let prev_tree = layer_idx.checked_sub(1).map(|prev| &trees[prev]);
        evaluate_layer(
            &layers[layer_idx],
            &layer_sequences[layer_idx],
            prev_tree,
            scale,
        )
    };
    #[cfg(all(
        feature = "parallel",
        any(not(target_arch = "wasm32"), feature = "wasm-threads")
    ))]
    let evaluated: Vec<Vec<EvaluatedSeg>> = if layers.len() > 1 {
        use rayon::prelude::*;
        (0..layers.len()).into_par_iter().map(eval_one).collect()
    } else {
        (0..layers.len()).map(eval_one).collect()
    };
    #[cfg(not(all(
        feature = "parallel",
        any(not(target_arch = "wasm32"), feature = "wasm-threads")
    )))]
    let evaluated: Vec<Vec<EvaluatedSeg>> = (0..layers.len()).map(eval_one).collect();

    // Stage 3: Sequential chained `curled_height` scalar recurrence.
    let mut prev_heights: Vec<f32> = Vec::new();
    let mut cur_heights: Vec<f32> = Vec::new();
    let mut output = Vec::with_capacity(layers.len());
    for (layer, segs) in layers.iter().zip(&evaluated) {
        cur_heights.clear();
        cur_heights.reserve(segs.len());
        let height = layer.height;
        let mut curled_lines = Vec::new();
        for seg in segs {
            let bottom_height = if seg.prev_hit == u32::MAX {
                0.0
            } else {
                prev_heights[seg.prev_hit as usize]
            };
            let curled = estimate_curled_up_height(
                seg.signed_distance,
                seg.avg_curvature,
                height,
                seg.width,
                bottom_height,
            );
            cur_heights.push(curled);
            if curled > CURLING_TOLERANCE_LIMIT {
                curled_lines.push(CurledLine {
                    x0: super::scale_trunc(seg.ax, scale),
                    y0: super::scale_trunc(seg.ay, scale),
                    x1: super::scale_trunc(seg.bx, scale),
                    y1: super::scale_trunc(seg.by, scale),
                    curled_height: curled,
                });
            }
        }
        std::mem::swap(&mut prev_heights, &mut cur_heights);
        output.push(curled_lines);
    }
    output
}

fn evaluate_layer(
    layer: &CurlEstimate<'_>,
    entities: &[ExternalEntityPoints],
    prev_tree: Option<&FloatLineDistanceTree<f32>>,
    scale: CoordinateScale,
) -> Vec<EvaluatedSeg> {
    let total_segs: usize = entities.iter().map(|(seq, _)| seq.len()).sum();
    let mut segs = Vec::with_capacity(total_segs);
    let mut needs_sign = false;
    for (sequence, width) in entities {
        let width = *width;
        let low = MALFORMATION_LOW_FACTOR * width;
        let high = MALFORMATION_HIGH_FACTOR * width;
        let squared_limit = if width > 0.0 {
            let limit = 3.05_f32 * width;
            limit * limit + 1e-6
        } else {
            f32::INFINITY
        };
        // `SupportSpotsGenerator.cpp:166-170`: `a = i > 0 ? annotated[i - 1]
        // : annotated[i]` — the i == 0 pair is DEGENERATE (a == b == the first
        // point) and still produces a line with the corner curvature.
        for index in 0..sequence.len() {
            let previous = index.saturating_sub(1);
            let (a, b) = (sequence[previous], sequence[index]);
            let a = (a.0 as f32 as f64, a.1 as f32 as f64);
            let b = (b.0 as f32 as f64, b.1 as f32 as f64);
            let middle = (
                f64::from((a.0 as f32 + b.0 as f32) * 0.5),
                f64::from((a.1 as f32 + b.1 as f32) * 0.5),
            );
            let (distance, prev_hit) = prev_tree
                .and_then(|tree| {
                    tree.nearest_within([middle.0 as f32, middle.1 as f32], squared_limit)
                })
                .map_or((f32::INFINITY, u32::MAX), |hit| {
                    (hit.squared_distance.sqrt(), hit.index as u32)
                });
            if distance > low && distance < high {
                needs_sign = true;
            }
            segs.push(EvaluatedSeg {
                ax: a.0,
                ay: a.1,
                bx: b.0,
                by: b.1,
                width,
                signed_distance: distance,
                avg_curvature: 0.0,
                prev_hit,
            });
        }
    }
    if !needs_sign {
        return segs;
    }

    let local_lines: Option<Vec<Line>> = if layer.lower_boundary.is_none() {
        layer
            .lower_slices
            .map(|slices| slices.iter().flat_map(ExPolygon::lines).collect::<Vec<_>>())
    } else {
        None
    };
    let local_tree = local_lines.as_deref().map(LineDistanceTree::new);
    let boundary = layer.lower_boundary.or(local_tree.as_ref());

    let mut offset = 0;
    for (sequence, width) in entities {
        let entity_segs = &mut segs[offset..offset + sequence.len()];
        offset += sequence.len();
        refine_entity_band(sequence, *width, boundary, scale, entity_segs);
    }
    segs
}

fn push_tree_lines(sequence: &[(f64, f64)], tree_lines: &mut Vec<[[f32; 2]; 2]>) {
    tree_lines.reserve(sequence.len());
    for index in 0..sequence.len() {
        let prev = index.saturating_sub(1);
        let (a, b) = (sequence[prev], sequence[index]);
        tree_lines.push([[a.0 as f32, a.1 as f32], [b.0 as f32, b.1 as f32]]);
    }
}

fn refine_entity_band(
    sequence: &[(f64, f64)],
    width: f32,
    boundary: Option<&LineDistanceTree<'_>>,
    scale: CoordinateScale,
    entity_segs: &mut [EvaluatedSeg],
) {
    let low = MALFORMATION_LOW_FACTOR * width;
    let high = MALFORMATION_HIGH_FACTOR * width;
    let mut entity_needs_curvature = false;
    for seg in entity_segs.iter_mut() {
        let distance = seg.signed_distance;
        if distance > low && distance < high {
            let middle = (
                f64::from((seg.ax as f32 + seg.bx as f32) * 0.5),
                f64::from((seg.ay as f32 + seg.by as f32) * 0.5),
            );
            let sign = boundary.map_or(1.0_f64, |tree| boundary_sign(tree, scale, middle, width));
            let signed = (f64::from(distance) * sign) as f32;
            seg.signed_distance = signed;
            entity_needs_curvature |= signed > low && signed < high;
        }
    }
    if !entity_needs_curvature {
        return;
    }
    let mut needed = vec![false; sequence.len()];
    for (index, seg) in entity_segs.iter().enumerate() {
        if seg.signed_distance > low && seg.signed_distance < high {
            needed[index.saturating_sub(1)] = true;
            needed[index] = true;
        }
    }
    let curvature = curvatures_for_needed(sequence, &needed);
    for (index, seg) in entity_segs.iter_mut().enumerate() {
        if seg.signed_distance > low && seg.signed_distance < high {
            let previous = index.saturating_sub(1);
            seg.avg_curvature = 0.5 * (curvature[previous] + curvature[index]);
        }
    }
}

fn boundary_sign(
    tree: &LineDistanceTree<'_>,
    scale: CoordinateScale,
    middle: (f64, f64),
    width: f32,
) -> f64 {
    let signed = signed_distance(tree, scale, middle);
    if signed + f64::from(0.5_f32 * width) < 0.0 {
        -1.0
    } else {
        1.0
    }
}
