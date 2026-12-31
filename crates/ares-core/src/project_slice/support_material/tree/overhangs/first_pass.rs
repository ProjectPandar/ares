//! `TreeSupport.cpp:899–1080` first-pass overhang, sharp-tail and cantilever checks.

use super::{SmartOverhangs, overlaps};
use crate::{
    CancelToken, SliceError,
    geometry::{
        BoundingBox, ClipperError, ExPolygon, FillRule, JoinType, Point, Polygon, difference_ex,
        intersection_ex, intersection_polygons_paths, offset_expolygon, offset_expolygons,
        union_ex, union_expolygons,
    },
    project_slice::{
        belt::{EPSILON, floor_context::BeltFloorContext},
        support_material::layer_input::to_polygons,
    },
};

#[derive(Default)]
struct FirstPassLayerResult {
    raw_overhangs: Vec<ExPolygon>,
    sharp_tails: Vec<ExPolygon>,
    cantilevers: Vec<ExPolygon>,
    max_cantilever_distance: f64,
    overhang_limit_exceeded: bool,
}

impl SmartOverhangs<'_> {
    pub(in super::super) fn detect_first_pass(
        &mut self,
        floor_at: impl Fn(usize) -> Option<(BeltFloorContext, f64)>,
        tilt_slope: [f64; 2],
        cancel: &CancelToken,
        map_error: fn(ClipperError) -> SliceError,
    ) -> Result<(), SliceError> {
        cancel.check()?;
        if self.layers.is_empty() {
            return Ok(());
        }
        let tilt_slope = tilt_slope
            .iter()
            .any(|slope| slope.abs() > EPSILON)
            .then_some(tilt_slope);
        self.initial_sharp_tails();
        if self.layers.len() <= 1 {
            return cancel.check();
        }
        let floors: Vec<_> = (1..self.layers.len()).map(floor_at).collect();
        let results = crate::parallel::par_range_map_ordered_try(floors.len(), cancel, |offset| {
            self.detect_layer_readonly((offset + 1, floors[offset], tilt_slope), cancel, map_error)
        })?;
        let automatic = self.automatic;
        for (offset, res) in results.into_iter().enumerate() {
            let layer = &mut self.layers[offset + 1];
            layer.raw_overhangs = res.raw_overhangs;
            if res.overhang_limit_exceeded {
                self.detect_sharp_tails = false;
                self.remove_small_overhangs = false;
                continue;
            }
            if automatic && self.detect_sharp_tails && !res.sharp_tails.is_empty() {
                layer
                    .sharp_tail_heights
                    .extend(std::iter::repeat_n(0.0, res.sharp_tails.len()));
                layer.sharp_tails.extend(res.sharp_tails);
                self.has_sharp_tails = true;
            }
            if !res.cantilevers.is_empty() {
                self.max_cantilever_distance = self
                    .max_cantilever_distance
                    .max(res.max_cantilever_distance);
                layer.cantilevers.extend(res.cantilevers);
                self.has_cantilever = true;
            }
        }
        cancel.check()
    }

    fn detect_layer_readonly(
        &self,
        (layer_index, floor, tilt_slope): (
            usize,
            Option<(BeltFloorContext, f64)>,
            Option<[f64; 2]>,
        ),
        cancel: &CancelToken,
        map_error: fn(ClipperError) -> SliceError,
    ) -> Result<FirstPassLayerResult, SliceError> {
        let automatic = self.automatic;
        let enforce_layers = self.object.enforce_support_layers.0 as usize;
        if !automatic && layer_index > enforce_layers {
            return Ok(FirstPassLayerResult::default());
        }
        let previous = &self.layers[layer_index - 1];
        let lower_offset = if layer_index < enforce_layers {
            -0.15 * self.extrusion_width
        } else {
            f64::from(previous.height as f32) / self.threshold_radians.tan()
        };
        let belt_lower = floor
            .map(|floor| self.belt_lower(layer_index, floor))
            .transpose()
            .map_err(map_error)?;
        let tilted_lower = match (floor, tilt_slope) {
            (None, Some(slope)) => {
                let [dx, dy] =
                    slope.map(|value| self.scale.scaled_delta(value * previous.height) as i64);
                Some(translate_lower(&previous.extrudable, Point::new(dx, dy)))
            }
            _ => None,
        };
        let lower = offset_expolygons(
            belt_lower
                .as_deref()
                .or(tilted_lower.as_deref())
                .unwrap_or(&previous.extrudable),
            self.scale.scaled_delta(lower_offset) as f32,
            JoinType::Square,
            0.0,
        )
        .map_err(map_error)?;
        let raw_overhangs =
            difference_ex(&self.layers[layer_index].extrudable, &lower).map_err(map_error)?;
        if raw_overhangs.len() > 100 {
            return Ok(FirstPassLayerResult {
                raw_overhangs,
                overhang_limit_exceeded: true,
                ..FirstPassLayerResult::default()
            });
        }
        let sharp_tails = if automatic {
            self.floating_sharp_tails(layer_index, belt_lower.as_deref(), cancel, map_error)?
        } else {
            Vec::new()
        };
        if raw_overhangs.is_empty() {
            return Ok(FirstPassLayerResult {
                raw_overhangs,
                sharp_tails,
                ..FirstPassLayerResult::default()
            });
        }
        let cantilever_base = offset_expolygons(
            &lower,
            self.scale
                .scaled_delta((self.extrusion_width - lower_offset).max(0.0) + 0.1)
                as f32,
            JoinType::Miter,
            3.0,
        )
        .map_err(map_error)?;
        let (cantilevers, max_cantilever_distance) =
            self.detect_cantilevers(&raw_overhangs, &cantilever_base, cancel, map_error)?;
        Ok(FirstPassLayerResult {
            raw_overhangs,
            sharp_tails,
            cantilevers,
            max_cantilever_distance,
            overhang_limit_exceeded: false,
        })
    }

    // TreeSupport.cpp:925–986 uses the belt at the current layer's bottom.
    fn belt_lower(
        &self,
        layer_index: usize,
        (floor, print_z): (BeltFloorContext, f64),
    ) -> Result<Vec<ExPolygon>, ClipperError> {
        let previous = &self.layers[layer_index - 1];
        let current = &self.layers[layer_index];
        let shift = floor.lower_layer_shift(previous.height, self.scale);
        let shifted = translate_lower(&previous.extrudable, shift);
        let lower = BoundingBox::from_expolygons(&previous.extrudable);
        let mut bounds = BoundingBox::from_expolygons(&current.extrudable);
        if let Some(lower) = lower {
            if let Some(bounds) = &mut bounds {
                bounds.merge_point(lower.min());
                bounds.merge_point(lower.max());
            } else {
                bounds = Some(lower);
            }
        }
        let Some(bounds) = bounds else {
            return Ok(shifted);
        };
        let bounds = bounds.inflated(self.scale.scaled_delta(10.0) as i64);
        let (min, max) = (bounds.min(), bounds.max());
        let window = Polygon::new(vec![
            min,
            Point::new(max.x(), min.y()),
            max,
            Point::new(min.x(), max.y()),
        ]);
        let belt = floor.half_plane(print_z - current.height, self.scale, true);
        let belt = intersection_polygons_paths(&belt, &[window])?;
        if belt.is_empty() {
            return Ok(shifted);
        }
        union_expolygons(&shifted, &union_ex(&belt, FillRule::NonZero)?)
    }

    fn initial_sharp_tails(&mut self) {
        let layer = &mut self.layers[0];
        let threshold = self.scale.scaled_delta(6.0);
        for polygon in &layer.extrudable {
            let bounds =
                BoundingBox::from_expolygon(polygon).expect("extrudable contour is nonempty");
            let width = (bounds.max().x() - bounds.min().x()) as f64;
            let height = (bounds.max().y() - bounds.min().y()) as f64;
            if !(width > threshold && height > threshold) {
                layer.sharp_tails.push(polygon.clone());
                layer.sharp_tail_heights.push(layer.height as f32);
            }
        }
    }

    fn floating_sharp_tails(
        &self,
        layer_index: usize,
        belt_lower: Option<&[ExPolygon]>,
        cancel: &CancelToken,
        map_error: fn(ClipperError) -> SliceError,
    ) -> Result<Vec<ExPolygon>, SliceError> {
        let extrudable = &self.layers[layer_index].extrudable;
        let lower = belt_lower.unwrap_or(&self.layers[layer_index - 1].extrudable);
        let distance = 0.1 * self.extrusion_width_scaled;
        let mut tails = Vec::new();
        visit_polygons(
            extrudable.len(),
            cancel,
            |index| {
                let polygon = &extrudable[index];
                let expanded = offset_expolygon(polygon, distance as f32, JoinType::Miter, 3.0)
                    .map_err(map_error)?;
                if overlaps(&expanded, lower).map_err(map_error)? {
                    return Ok(false);
                }
                let eroded = offset_expolygon(polygon, (-distance) as f32, JoinType::Miter, 3.0)
                    .map_err(map_error)?;
                Ok(!eroded.is_empty())
            },
            |index, is_tail| {
                if is_tail {
                    tails.push(extrudable[index].clone());
                }
            },
        )?;
        Ok(tails)
    }

    fn detect_cantilevers(
        &self,
        raw: &[ExPolygon],
        base: &[crate::geometry::ExPolygon],
        cancel: &CancelToken,
        map_error: fn(ClipperError) -> SliceError,
    ) -> Result<(Vec<ExPolygon>, f64), SliceError> {
        let threshold = self.scale.scaled_delta(3.0);
        let mut cantilevers = Vec::new();
        let mut max_distance = 0.0_f64;
        visit_polygons(
            raw.len(),
            cancel,
            |index| {
                let polygon = &raw[index];
                let boundary = to_polygons(
                    &intersection_ex(std::slice::from_ref(polygon), base).map_err(map_error)?,
                );
                if boundary.is_empty() {
                    return Ok(None);
                }
                let mut maximum: f64 = 0.0;
                for point in polygon.contour().points() {
                    maximum = maximum.max(nearest_vertex_distance(*point, &boundary));
                }
                Ok(Some(maximum))
            },
            |index, maximum| {
                if let Some(maximum) = maximum
                    && maximum > threshold
                {
                    max_distance = max_distance.max(maximum);
                    cantilevers.push(raw[index].clone());
                }
            },
        )?;
        Ok((cantilevers, max_distance))
    }
}

fn translate_lower(lower: &[ExPolygon], shift: Point) -> Vec<ExPolygon> {
    let translate = |polygon: &Polygon| {
        Polygon::new(
            polygon
                .points()
                .iter()
                .map(|point| Point::new(point.x() + shift.x(), point.y() + shift.y()))
                .collect(),
        )
    };
    lower
        .iter()
        .map(|region| {
            ExPolygon::new(
                translate(region.contour()),
                region.holes().iter().map(translate).collect(),
            )
        })
        .collect()
}

fn visit_polygons<T: Send>(
    len: usize,
    cancel: &CancelToken,
    check: impl Fn(usize) -> Result<T, SliceError> + Send + Sync,
    mut merge: impl FnMut(usize, T),
) -> Result<(), SliceError> {
    #[cfg(all(
        feature = "parallel",
        any(not(target_arch = "wasm32"), feature = "wasm-threads")
    ))]
    if len >= 4 && rayon::current_thread_index().is_none() && rayon::current_num_threads() > 1 {
        for (index, result) in crate::parallel::par_range_map_ordered_try(len, cancel, check)?
            .into_iter()
            .enumerate()
        {
            merge(index, result);
        }
        return Ok(());
    }
    for index in 0..len {
        cancel.check()?;
        merge(index, check(index)?);
    }
    cancel.check()
}

fn nearest_vertex_distance(point: Point, polygons: &[Polygon]) -> f64 {
    let min_sq = polygons
        .iter()
        .flat_map(|polygon| polygon.points())
        .map(|vertex| {
            let dx = (vertex.x() - point.x()) as f64;
            let dy = (vertex.y() - point.y()) as f64;
            dx * dx + dy * dy
        })
        .fold(f64::MAX, f64::min);
    if min_sq == f64::MAX {
        f64::MAX
    } else {
        min_sq.sqrt()
    }
}
