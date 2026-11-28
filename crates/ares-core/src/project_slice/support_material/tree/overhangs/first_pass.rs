//! `TreeSupport.cpp:899–1080` first-pass overhang, sharp-tail and cantilever checks.

use super::{SmartOverhangs, overlaps};
use crate::{
    CancelToken, SliceError,
    geometry::{
        BoundingBox, ClipperError, JoinType, Point, Polygon, difference_ex, intersection_ex,
        offset_expolygon, offset_expolygons,
    },
    project_slice::support_material::layer_input::to_polygons,
};

impl SmartOverhangs<'_> {
    pub(in super::super) fn detect_first_pass(
        &mut self,
        cancel: &CancelToken,
        map_error: fn(ClipperError) -> SliceError,
    ) -> Result<(), SliceError> {
        cancel.check()?;
        let start = web_time::Instant::now();
        for layer in 0..self.layers.len() {
            cancel.check()?;
            self.detect_layer(layer, || start.elapsed().as_secs_f64(), cancel, map_error)?;
        }
        cancel.check()
    }

    fn detect_layer(
        &mut self,
        layer_index: usize,
        elapsed_seconds: impl FnOnce() -> f64,
        cancel: &CancelToken,
        map_error: fn(ClipperError) -> SliceError,
    ) -> Result<(), SliceError> {
        let automatic = self.automatic;
        let enforce_layers = self.object.enforce_support_layers.0 as usize;
        if !automatic && layer_index > enforce_layers {
            return Ok(());
        }
        if layer_index == 0 {
            self.initial_sharp_tails();
            return Ok(());
        }
        let lower_offset = if layer_index < enforce_layers {
            -0.15 * self.extrusion_width
        } else {
            f64::from(self.layers[layer_index - 1].height as f32) / self.threshold_radians.tan()
        };
        let lower = offset_expolygons(
            &self.layers[layer_index - 1].extrudable,
            self.scale.scaled_delta(lower_offset) as f32,
            JoinType::Square,
            0.0,
        )
        .map_err(map_error)?;
        self.layers[layer_index].raw_overhangs =
            difference_ex(&self.layers[layer_index].extrudable, &lower).map_err(map_error)?;
        if elapsed_seconds() > 30.0 || self.layers[layer_index].raw_overhangs.len() > 100 {
            self.detect_sharp_tails = false;
            self.remove_small_overhangs = false;
            return Ok(());
        }
        if automatic && self.detect_sharp_tails {
            self.floating_sharp_tails(layer_index, cancel, map_error)?;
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
        self.detect_cantilevers(layer_index, &cantilever_base, cancel, map_error)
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
        &mut self,
        layer_index: usize,
        cancel: &CancelToken,
        map_error: fn(ClipperError) -> SliceError,
    ) -> Result<(), SliceError> {
        let (below, above) = self.layers.split_at_mut(layer_index);
        let current = &mut above[0];
        let extrudable = &current.extrudable;
        let lower = &below[layer_index - 1].extrudable;
        let distance = 0.1 * self.extrusion_width_scaled;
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
                    current.sharp_tails.push(extrudable[index].clone());
                    current.sharp_tail_heights.push(0.0);
                    self.has_sharp_tails = true;
                }
            },
        )
    }

    fn detect_cantilevers(
        &mut self,
        layer_index: usize,
        base: &[crate::geometry::ExPolygon],
        cancel: &CancelToken,
        map_error: fn(ClipperError) -> SliceError,
    ) -> Result<(), SliceError> {
        let layer = &mut self.layers[layer_index];
        let raw = &layer.raw_overhangs;
        let threshold = self.scale.scaled_delta(3.0);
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
                    self.max_cantilever_distance = self.max_cantilever_distance.max(maximum);
                    layer.cantilevers.push(raw[index].clone());
                    self.has_cantilever = true;
                }
            },
        )
    }
}

fn visit_polygons<T: Send>(
    len: usize,
    cancel: &CancelToken,
    check: impl Fn(usize) -> Result<T, SliceError> + Send + Sync,
    mut merge: impl FnMut(usize, T),
) -> Result<(), SliceError> {
    // Tiny ranges and a single worker cannot amortize dispatch and collection.
    #[cfg(all(feature = "parallel", not(target_arch = "wasm32")))]
    if len >= 4 && rayon::current_num_threads() > 1 {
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
    polygons
        .iter()
        .flat_map(|polygon| polygon.points())
        .map(|vertex| {
            let dx = (vertex.x() - point.x()) as f64;
            let dy = (vertex.y() - point.y()) as f64;
            (dx * dx + dy * dy).sqrt()
        })
        .fold(f64::MAX, f64::min)
}
