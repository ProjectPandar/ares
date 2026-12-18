//! ExtrusionProcessor.hpp:174–261: midpoint discovery and in-place sample retention.

use super::printing_state::PrintingState;
use super::sections::{distance, interpolate};
use super::{BoundaryContext, ExtendedPoint};

pub(super) struct Subspan {
    start: f64,
    end: f64,
    d_start: f32,
    d_end: f32,
    depth: i32,
}

impl BoundaryContext<'_> {
    pub(super) fn add_interior_points(
        &self,
        (points, sampled_points): (&mut Vec<ExtendedPoint>, &mut Vec<ExtendedPoint>),
        (interior, pending): (&mut Vec<(f64, f32)>, &mut Vec<Subspan>),
        minimum_slowdown_distance: f32,
        printing: &PrintingState<'_>,
    ) {
        if minimum_slowdown_distance <= 0.0 && printing.fan_threshold < 0.0 {
            return;
        }
        let maximum_spacing = 2.0_f64.max(4.0 * self.minimum_spacing);
        let base_limit = printing.base_distance_limit();
        sampled_points.clear();
        for (index, pair) in points.windows(2).enumerate() {
            let endpoints = [pair[0], pair[1]];
            self.discover_samples(endpoints, (maximum_spacing, base_limit), interior, pending);
            retain_samples(interior, endpoints, printing);
            if !interior.is_empty() && sampled_points.is_empty() {
                sampled_points.reserve(points.len() + 8);
                sampled_points.extend_from_slice(&points[..=index]);
            }
            if !sampled_points.is_empty() {
                sampled_points.extend(interior.iter().map(|&(factor, distance)| ExtendedPoint {
                    distance,
                    ..interpolate(endpoints[0], endpoints[1], factor)
                }));
                sampled_points.push(endpoints[1]);
            }
        }
        if !sampled_points.is_empty() {
            std::mem::swap(points, sampled_points);
        }
    }

    fn discover_samples(
        &self,
        endpoints: [ExtendedPoint; 2],
        (maximum_spacing, base_limit): (f64, f32),
        interior: &mut Vec<(f64, f32)>,
        pending: &mut Vec<Subspan>,
    ) {
        interior.clear();
        let length = distance(endpoints[0], endpoints[1]);
        let planar = endpoints[0].z == 0.0 && endpoints[1].z == 0.0;
        if length >= maximum_spacing {
            let root = Subspan {
                start: 0.0,
                end: 1.0,
                d_start: endpoints[0].distance,
                d_end: endpoints[1].distance,
                depth: 10,
            };
            let req = f64::from(self.offset - base_limit) + 1e-3;
            let whole_segment_in_base = planar
                && endpoints[0].distance <= base_limit - 1e-3
                && endpoints[1].distance <= base_limit - 1e-3
                && (self.subspan_stays_in_base(&root, length, base_limit)
                    || (req > 0.0
                        && !self.tree.any_segment_within_sq(
                            [endpoints[0].x, endpoints[0].y],
                            [endpoints[1].x, endpoints[1].y],
                            req * req,
                        )));
            if !whole_segment_in_base {
                pending.push(root);
            }
        }
        while let Some(span) = pending.pop() {
            let sub_len = (span.end - span.start) * length;
            if span.depth <= 0 || sub_len < maximum_spacing {
                continue;
            }
            if planar && self.subspan_stays_in_base(&span, sub_len, base_limit) {
                continue;
            }
            let middle = 0.5 * (span.start + span.end);
            let point = self.sample(interpolate(endpoints[0], endpoints[1], middle));
            interior.push((middle, point.distance));
            pending.push(Subspan {
                start: span.start,
                end: middle,
                d_start: span.d_start,
                d_end: point.distance,
                depth: span.depth - 1,
            });
            pending.push(Subspan {
                start: middle,
                end: span.end,
                d_start: point.distance,
                d_end: span.d_end,
                depth: span.depth - 1,
            });
        }
        interior.sort_unstable_by(|left, right| left.0.total_cmp(&right.0));
    }

    #[inline]
    fn subspan_stays_in_base(&self, span: &Subspan, sub_len: f64, base_limit: f32) -> bool {
        if span.d_start > base_limit || span.d_end > base_limit {
            return false;
        }
        let r0 = f64::from(self.offset - span.d_start) - 1e-4;
        let r1 = f64::from(self.offset - span.d_end) - 1e-4;
        if r0 <= 0.0 || r1 <= 0.0 {
            return false;
        }
        let min_clear = 0.5 * (r0 + r1 - sub_len);
        min_clear > 0.0 && (f64::from(self.offset) - min_clear) as f32 + 1e-4 <= base_limit
    }
}

fn retain_samples(
    interior: &mut Vec<(f64, f32)>,
    endpoints: [ExtendedPoint; 2],
    printing: &PrintingState<'_>,
) {
    let mut kept = 0;
    for index in 0..interior.len() {
        let sample = interior[index].1;
        let at_start = kept == 0;
        let at_end = index + 1 == interior.len();
        let before = if at_start {
            endpoints[0].distance
        } else {
            interior[kept - 1].1
        };
        let after = if at_end {
            endpoints[1].distance
        } else {
            interior[index + 1].1
        };
        let worth_before = !printing.same(sample, before)
            && (!at_start || printing.slower_or_cooled(sample, before));
        let worth_after =
            !printing.same(sample, after) && (!at_end || printing.slower_or_cooled(sample, after));
        if worth_before || worth_after {
            interior[kept] = interior[index];
            kept += 1;
        }
    }
    interior.truncate(kept);
}
