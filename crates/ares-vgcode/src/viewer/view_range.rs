// The view-range kernel ported from AGPL-licensed OrcaSlicer
// `src/libvgcode/src/ViewerImpl.cpp:1713-1815`.

use crate::{Interval, MoveType, OptionType, PathVertex, move_type_to_option, settings::Settings};

use super::ViewerImpl;

/// `is_visible` (ViewerImpl.cpp:1713-1726): options by option visibility,
/// extrusions by role visibility, other moves hidden.
fn is_visible(v: &PathVertex, settings: &Settings) -> bool {
    match move_type_to_option(v.move_type) {
        Some(option) => settings.options_visibility[option.index()],
        None => {
            v.move_type == MoveType::Extrude && settings.extrusion_roles_visibility[v.role.index()]
        }
    }
}

impl ViewerImpl {
    /// `update_view_full_range` (ViewerImpl.cpp:1728-1815).
    pub(super) fn update_view_full_range(&mut self) {
        let layers_range = self.layers.get_view_range();
        let Some(first) = self.full_range_start(layers_range[0]) else {
            self.view_range.set_full(0, 0);
            return;
        };
        let last = self.full_range_end(first, layers_range[1]);
        if first == last {
            self.view_range.set_full(0, 0);
            return;
        }
        self.view_range.set_full(first, last);

        if self.settings.top_layer_only_view_range {
            let full = self.view_range.get_full();
            self.view_range
                .set_enabled(self.top_layer_start(full[0], layers_range), full[1]);
        } else {
            self.view_range
                .set_enabled_interval(self.view_range.get_full());
        }
    }

    fn extendable(&self, v: &PathVertex) -> bool {
        (self.is_option_visible(OptionType::Travels) && v.is_travel())
            || (self.is_option_visible(OptionType::Wipes) && v.is_wipe())
    }

    /// First vertex index with `layer_id >= layer` when `monotonic_layers` holds.
    #[inline]
    fn first_vertex_at_or_after_layer(&self, layer: usize) -> usize {
        if layer >= self.layer_first_vertex.len() {
            self.vertices.len()
        } else {
            self.layer_first_vertex[layer] as usize
        }
    }

    /// ViewerImpl.cpp:1734-1756: first visible vertex from the bottom layer.
    fn full_range_start(&self, bottom_layer: usize) -> Option<usize> {
        let mut first = if self.monotonic_layers {
            let start = self.first_vertex_at_or_after_layer(bottom_layer);
            start
                + self.vertices[start..]
                    .iter()
                    .position(|v| is_visible(v, &self.settings))?
        } else {
            self.vertices.iter().position(|v| {
                v.layer_id as usize >= bottom_layer && is_visible(v, &self.settings)
            })?
        };
        // If the first vertex is an extrusion, add an extra step to properly detect the first segment
        if first > 0 && self.vertices[first].move_type == MoveType::Extrude {
            first -= 1;
        }
        // if the global range starts with a travel/wipe move, extend it to the travel/wipe start
        while first > 0 && self.extendable(&self.vertices[first]) {
            first -= 1;
        }
        Some(first)
    }

    /// ViewerImpl.cpp:1758-1789: last vertex up to the top layer, without
    /// disabled trailing options, extended over a trailing travel / wipe.
    fn full_range_end(&self, first: usize, top_layer: usize) -> usize {
        let vertices = &self.vertices;
        let mut last = if self.monotonic_layers {
            top_layer
                .checked_add(1)
                .map_or(vertices.len(), |next| {
                    self.first_vertex_at_or_after_layer(next)
                })
                .max(first)
        } else {
            first
                + vertices[first..]
                    .iter()
                    .take_while(|v| v.layer_id as usize <= top_layer)
                    .count()
        };
        if last != first {
            last -= 1;
        }
        // remove disabled trailing options, if any
        while last != first && !is_visible(&vertices[last], &self.settings) {
            last -= 1;
        }
        // if the global range ends with a travel/wipe move, extend it to the travel/wipe end
        while last + 1 < vertices.len()
            && self.extendable(&vertices[last])
            && vertices[last + 1].move_type == vertices[last].move_type
        {
            last += 1;
        }
        last
    }

    /// ViewerImpl.cpp:2092-2106: one step before the first visible vertex of
    /// the top layer, one more in spiral vase mode with a single layer shown.
    fn top_layer_start(&self, full_first: usize, layers_range: Interval) -> usize {
        let (mut top_first, shortened) = if self.monotonic_layers {
            let jump = self
                .first_vertex_at_or_after_layer(layers_range[1])
                .max(full_first);
            let mut idx = jump;
            let mut shortened = jump > full_first;
            while idx < self.vertices.len() && !is_visible(&self.vertices[idx], &self.settings) {
                idx += 1;
                shortened = true;
            }
            (idx, shortened)
        } else {
            let mut idx = full_first;
            let mut shortened = false;
            while idx < self.vertices.len()
                && ((self.vertices[idx].layer_id as usize) < layers_range[1]
                    || !is_visible(&self.vertices[idx], &self.settings))
            {
                idx += 1;
                shortened = true;
            }
            (idx, shortened)
        };
        if shortened {
            top_first = top_first.saturating_sub(1);
        }
        if self.settings.spiral_vase_mode
            && layers_range[0] > 0
            && layers_range[0] == layers_range[1]
        {
            top_first = top_first.saturating_sub(1);
        }
        top_first
    }
}
