// Ports the rendering-neutral layer-coloring and filament translucency/dimming
// settings of AGPL-licensed OrcaSlicer `src/libvgcode/src/ViewerImpl.cpp`:
// `set_layer_colors` (`:1405-1440`), `set_dim_previous_layers` (`:1586-1592`),
// `set_translucent_filaments` (`:1594-1600`), and
// `set_dim_previous_layers_brightness` (`:1602-1607`).

use super::ViewerImpl;
use crate::{Color, ColorWithAlpha, DUMMY_COLOR, TimeMode};

/// Rendering-neutral layer-coloring state from `ViewerImpl::set_layer_colors`
/// (`ViewerImpl.cpp:1405-1440`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LayerColorsState {
    pub lit_layers: [i32; 2],
    pub grey_below_layer: i32,
    pub dim_brightness: f32,
    pub kept_vertex: i32,
}

impl ViewerImpl {
    /// `ViewerImpl::get_time_mode` (`ViewerImpl.hpp:107`).
    pub fn get_time_mode(&self) -> TimeMode {
        self.settings.time_mode
    }

    /// `ViewerImpl::set_time_mode` (`ViewerImpl.cpp:1556-1564`).
    pub fn set_time_mode(&mut self, mode: TimeMode) {
        self.settings.time_mode = mode;
        self.settings.update_colors = true;
        for v in &mut self.vertices {
            v.layer_duration = self.layers.get_layer_time(mode, v.layer_id as usize);
        }
    }

    /// `ViewerImpl::is_dim_previous_layers` (`ViewerImpl.hpp:121`).
    pub fn is_dim_previous_layers(&self) -> bool {
        self.settings.dim_previous_layers
    }

    /// `ViewerImpl::set_dim_previous_layers` (`ViewerImpl.cpp:1586-1592`).
    pub fn set_dim_previous_layers(&mut self, value: bool) {
        if self.settings.dim_previous_layers == value {
            return;
        }
        self.settings.dim_previous_layers = value;
    }

    /// `ViewerImpl::get_dim_previous_layers_brightness` (`ViewerImpl.hpp:123`).
    pub fn get_dim_previous_layers_brightness(&self) -> f32 {
        self.settings.dim_previous_layers_brightness
    }

    /// `ViewerImpl::set_dim_previous_layers_brightness` (`ViewerImpl.cpp:1602-1607`).
    pub fn set_dim_previous_layers_brightness(&mut self, value: f32) {
        if value.is_nan() {
            return;
        }
        let clamped = value.clamp(0.0, 1.0);
        if self.settings.dim_previous_layers_brightness == clamped {
            return;
        }
        self.settings.dim_previous_layers_brightness = clamped;
    }

    /// `ViewerImpl::is_translucent_filaments` (`ViewerImpl.hpp:127`).
    pub fn is_translucent_filaments(&self) -> bool {
        self.settings.translucent_filaments
    }

    /// `ViewerImpl::set_translucent_filaments` (`ViewerImpl.cpp:1594-1600`).
    pub fn set_translucent_filaments(&mut self, value: bool) {
        if self.settings.translucent_filaments == value {
            return;
        }
        self.settings.translucent_filaments = value;
        self.settings.update_colors = true;
    }

    /// Rendering-neutral parameters computed by `ViewerImpl::set_layer_colors`
    /// (`ViewerImpl.cpp:1405-1440`).
    pub fn layer_colors_state(&self) -> LayerColorsState {
        let layers_range = self.layers.get_view_range();
        let top_layer_id = if self.settings.top_layer_only_view_range {
            layers_range[1]
        } else {
            0
        };
        let color_top_layer_only =
            self.view_range.get_full()[1] != self.view_range.get_visible()[1];
        let inspecting_top_layer =
            layers_range[1] + 1 < self.layers.count() || color_top_layer_only;
        let inspecting_bottom_layer = layers_range[0] > 0;
        let dim_previous_layers = self.settings.dim_previous_layers
            && self.settings.top_layer_only_view_range
            && !self.layers.empty()
            && (inspecting_top_layer || inspecting_bottom_layer);
        LayerColorsState {
            lit_layers: [
                if dim_previous_layers && inspecting_bottom_layer {
                    layers_range[0] as i32
                } else {
                    -1
                },
                if dim_previous_layers && inspecting_top_layer {
                    layers_range[1] as i32
                } else {
                    -1
                },
            ],
            grey_below_layer: if color_top_layer_only {
                top_layer_id as i32
            } else {
                0
            },
            dim_brightness: if dim_previous_layers {
                self.settings.dim_previous_layers_brightness
            } else {
                -1.0
            },
            kept_vertex: if self.settings.spiral_vase_mode {
                self.view_range.get_enabled()[0] as i32
            } else {
                -1
            },
        }
    }

    /// `update_colors_texture` RGB projection: `colors`, dark grey below the
    /// top layer of a top-layer-only view while the visible range ends before
    /// the full range.
    pub fn texture_colors(&mut self) -> Vec<Color> {
        self.texture_colors_range(0..self.vertices.len())
    }

    /// Whether `texture_colors_range` grays out vertices below the top layer
    /// (`ViewerImpl::set_layer_colors`, `ViewerImpl.cpp:1407-1438`).
    pub fn colors_top_layer_only(&self) -> bool {
        self.settings.top_layer_only_view_range
            && self.layers.get_view_range()[1] > 0
            && self.view_range.get_full()[1] != self.view_range.get_visible()[1]
    }

    pub fn texture_colors_range(&mut self, range: std::ops::Range<usize>) -> Vec<Color> {
        self.texture_colors_rgba_range(range)
            .into_iter()
            .map(|c| [c[0], c[1], c[2]])
            .collect()
    }

    /// Full RGBA vertex colors matching `texture_colors`, preserving per-vertex alpha.
    pub fn texture_colors_rgba(&mut self) -> Vec<ColorWithAlpha> {
        self.texture_colors_rgba_range(0..self.vertices.len())
    }

    pub fn texture_colors_rgba_range(
        &mut self,
        range: std::ops::Range<usize>,
    ) -> Vec<ColorWithAlpha> {
        if self.settings.update_colors {
            self.update_colors();
        }
        let state = self.layer_colors_state();
        if state.dim_brightness < 0.0 && state.grey_below_layer <= 0 {
            return self.vertices_colors[range].to_vec();
        }
        // Shaders.hpp:70-80 (`decode_color`): dim or grey layers outside lit_layers / kept_vertex.
        range
            .clone()
            .zip(
                self.vertices[range.clone()]
                    .iter()
                    .zip(&self.vertices_colors[range]),
            )
            .map(|(i, (v, &color))| project_layer_color(state, i as i32, v.layer_id as i32, color))
            .collect()
    }
}

/// `Shaders.hpp:70-80` (`decode_color`): dim or grey vertices outside
/// `kept_vertex` and `lit_layers`, preserving alpha.
fn project_layer_color(
    state: LayerColorsState,
    id: i32,
    layer: i32,
    color: ColorWithAlpha,
) -> ColorWithAlpha {
    if id == state.kept_vertex || layer == state.lit_layers[0] || layer == state.lit_layers[1] {
        return color;
    }
    if state.dim_brightness >= 0.0 {
        let dim = |c: u8| (f32::from(c) * state.dim_brightness).floor() as u8;
        return [dim(color[0]), dim(color[1]), dim(color[2]), color[3]];
    }
    if layer < state.grey_below_layer {
        return [DUMMY_COLOR[0], DUMMY_COLOR[1], DUMMY_COLOR[2], color[3]];
    }
    color
}
