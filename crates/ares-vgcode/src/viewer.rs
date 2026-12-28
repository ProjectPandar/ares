// Ports the view-range and color logic of AGPL-licensed OrcaSlicer `src/libvgcode/src/ViewerImpl.hpp` and `src/ViewerImpl.cpp`.

use std::collections::BTreeMap;

use crate::extrusion_roles::add_times;
use crate::{
    ColorPrint, ColorWithAlpha, DUMMY_COLOR_WITH_ALPHA, ExtrusionRoles, GCodeExtrusionRole,
    GCodeInputData, Interval, Layers, MoveType, OptionType, PaletteWithAlpha, PathVertex, TimeMode,
    ViewRange, move_type_to_option, settings::Settings,
};

mod color_print;
mod colors;
mod custom_gcode_overview;
#[cfg(feature = "ares-core-convert")]
pub use color_print::color_print_legend;
pub use color_print::{
    ColorPrintLegend, ColorPrintRange, ExtruderColorPrints, MissingColorVolume, PartialTime,
    PartialTimeKind, PrintedColor,
};
pub use custom_gcode_overview::CustomGCodeOverviewRow;
#[cfg(feature = "ares-core-convert")]
pub use custom_gcode_overview::custom_gcode_overview;
mod enabled;
mod heights_widths;
mod layer_colors;
mod palettes;
mod queries;
mod view_range;
pub use colors::{DEFAULT_EXTRUSION_ROLES_COLORS, DEFAULT_OPTIONS_COLORS};
pub use layer_colors::LayerColorsState;
pub use queries::{DEFAULT_BOUNDING_BOX_MOVE_TYPES, DEFAULT_EXTRUSION_BOUNDING_BOX_ROLES};

/// `ViewerImpl` state behind the layer and view ranges: vertices, layers,
/// visibility settings, the full / enabled / visible `ViewRange`, enabled
/// segments and options, color ranges and vertex colors. Textures and drawing
/// belong to the renderer.
#[derive(Clone, Debug, Default)]
pub struct ViewerImpl {
    settings: Settings,
    layers: Layers,
    view_range: ViewRange,
    vertices: Vec<PathVertex>,
    total_time: [f32; TimeMode::COUNT],
    // ViewerImpl.hpp:270-281: for each layer, the index of its first vertex
    // and the running time at that vertex, so `get_estimated_time_at` only
    // accumulates the vertices of one layer.
    layer_first_vertex: Vec<u32>,
    layer_start_times: Vec<[f32; TimeMode::COUNT]>,
    /// True when vertex `layer_id`s are non-decreasing and `< layer_first_vertex.len()`,
    /// enabling O(1) `layer_first_vertex` indexing in `update_view_full_range`.
    monotonic_layers: bool,
    travels_time: [f32; TimeMode::COUNT],
    extrusion_roles: ExtrusionRoles,
    options: Vec<OptionType>,
    tool_colors: PaletteWithAlpha,
    color_print_colors: PaletteWithAlpha,
    palettes: palettes::ViewerPalettes,
    /// `m_used_extruders`: ordered per-extruder ColorPrint transitions.
    used_extruders: BTreeMap<u8, Vec<ColorPrint>>,
    vertices_colors: Vec<ColorWithAlpha>,
    has_translucent_colors: bool,
    enabled_translucent_segments_count: usize,
    settings_used_for_ranges: Option<Settings>,
    ranges: colors::ColorRanges,
    valid_lines: Vec<bool>,
    enabled_segments: Vec<u32>,
    enabled_options: Vec<u32>,
    radii: heights_widths::Radii,
}

impl ViewerImpl {
    /// `load` (ViewerImpl.cpp:985-1230): vertices, layers, per-vertex
    /// `layer_duration`, and view ranges.
    pub fn load(&mut self, data: GCodeInputData) {
        if data.vertices.is_empty() {
            return;
        }
        self.reset();
        self.vertices = data.vertices;
        self.tool_colors = data.tools_colors;
        self.color_print_colors = data.color_print_colors;
        self.settings.spiral_vase_mode = data.spiral_vase_mode;
        let vertices_len = self.vertices.len();
        self.valid_lines.reserve(vertices_len);
        let mut total_time = [0.0; TimeMode::COUNT];
        let mut monotonic_layers = true;
        let mut prev_layer_id = 0u32;
        let mut max_layer_id = 0usize;
        for i in 0..vertices_len {
            let v = &self.vertices[i];
            let time_before_vertex = total_time;
            self.layers.update(v, i as u32);
            if i > 0 && v.layer_id < prev_layer_id {
                monotonic_layers = false;
            }
            prev_layer_id = v.layer_id;
            let layer_id = v.layer_id as usize;
            max_layer_id = max_layer_id.max(layer_id);
            if self.layer_first_vertex.len() < self.layers.count() {
                let new_len = self.layers.count();
                self.layer_first_vertex.resize(new_len, u32::MAX);
                self.layer_start_times
                    .resize(new_len, [0.0; TimeMode::COUNT]);
            }
            if layer_id < self.layer_first_vertex.len()
                && self.layer_first_vertex[layer_id] == u32::MAX
            {
                self.layer_first_vertex[layer_id] = i as u32;
                self.layer_start_times[layer_id] = time_before_vertex;
            }
            let valid_line = i + 1 < vertices_len && {
                let next = &self.vertices[i + 1];
                next.position != v.position
                    && next.move_type == v.move_type
                    && v.move_type != MoveType::Seam
            };
            self.valid_lines.push(valid_line);
            // ViewerImpl.cpp:1007-1026: timestamp includes this vertex.
            add_times(&mut total_time, v.times);
            if v.move_type == MoveType::Travel {
                add_times(&mut self.travels_time, v.times);
            }
            // ViewerImpl.cpp:1150-1152: record detected options.
            if let Some(option) = move_type_to_option(v.move_type) {
                self.options.push(option);
            }
            if v.move_type != MoveType::Extrude {
                continue;
            }
            self.extrusion_roles.add(v.role, v.times);
            let colors = self.used_extruders.entry(v.extruder_id).or_default();
            if colors.last().is_none_or(|last| last.color_id != v.color_id) {
                colors.push(ColorPrint {
                    extruder_id: v.extruder_id,
                    color_id: v.color_id,
                    layer_id: v.layer_id,
                    times: total_time,
                });
            }
        }
        // ViewerImpl.cpp:1219-1221: sort and deduplicate detected options.
        self.options.sort_unstable_by_key(|option| option.index());
        self.options.dedup();
        // `update_colors` (ViewerImpl.cpp:1465-1474): a tool color up to the
        // max used extruder id.
        if let Some((&max, _)) = self.used_extruders.last_key_value() {
            let len = self.tool_colors.len().max(usize::from(max) + 1);
            self.tool_colors.resize(len, DUMMY_COLOR_WITH_ALPHA);
        }
        self.total_time = total_time;
        // ViewerImpl.cpp:1227-1228: fall back to Normal when active mode has no time.
        if self.settings.time_mode != TimeMode::Normal
            && self.total_time[self.settings.time_mode.index()] == 0.0
        {
            self.settings.time_mode = TimeMode::Normal;
        }
        // ViewerImpl.cpp:1182-1185: populate layer_duration from accumulated layer times.
        let time_mode = self.settings.time_mode;
        for v in &mut self.vertices {
            v.layer_duration = self.layers.get_layer_time(time_mode, v.layer_id as usize);
        }
        self.finalize_layer_time_caches(vertices_len as u32, total_time);
        self.monotonic_layers = monotonic_layers
            && !self.layers.empty()
            && max_layer_id < self.layer_first_vertex.len();
        if !self.layers.empty() {
            self.layers.set_view_range(0, self.layers.count() - 1);
        }
        self.update_view_full_range();
        self.view_range
            .set_visible_interval(self.view_range.get_enabled());
        // ViewerImpl.cpp:1289-1295: populate ranges, colors, and enabled entities on load.
        self.update_colors();
        self.update_enabled_entities();
    }

    /// `load` (ViewerImpl.cpp:1189-1213): fills any layer with no vertex of its
    /// own and walks back to front so `layer_first_vertex` stays non-decreasing
    /// and `layer_start_times` matches the ordered prefix sum at that index.
    fn finalize_layer_time_caches(
        &mut self,
        vertices_count: u32,
        total_time: [f32; TimeMode::COUNT],
    ) {
        for (first, start_time) in self
            .layer_first_vertex
            .iter_mut()
            .zip(&mut self.layer_start_times)
        {
            if *first == u32::MAX {
                *first = vertices_count;
                *start_time = total_time;
            }
        }
        for i in (1..self.layer_first_vertex.len()).rev() {
            if self.layer_first_vertex[i] < self.layer_first_vertex[i - 1] {
                self.layer_first_vertex[i - 1] = self.layer_first_vertex[i];
                self.layer_start_times[i - 1] = self.layer_start_times[i];
            }
        }
    }

    pub fn vertices(&self) -> &[PathVertex] {
        &self.vertices
    }

    pub fn layers(&self) -> &Layers {
        &self.layers
    }

    /// ViewerImpl.cpp:1717-1732: layer-seeded partial sum; `id >= size`
    /// (and an out-of-range mode, impossible with the typed index) is 0.0.
    pub fn get_estimated_time_at(&self, id: usize) -> f32 {
        if id >= self.vertices.len() {
            return 0.0;
        }
        let mode = self.settings.time_mode.index();
        let mut first = 0;
        let mut time = 0.0;
        let layer = self.vertices[id].layer_id as usize;
        if layer < self.layer_first_vertex.len() && self.layer_first_vertex[layer] as usize <= id {
            first = self.layer_first_vertex[layer] as usize;
            time = self.layer_start_times[layer][mode];
        }
        for v in &self.vertices[first..=id] {
            time += v.times[mode];
        }
        time
    }

    /// ViewerImpl.hpp:179.
    pub fn get_estimated_time(&self) -> f32 {
        self.total_time[self.settings.time_mode.index()]
    }

    /// ViewerImpl.hpp:141.
    pub fn get_extrusion_roles(&self) -> impl Iterator<Item = GCodeExtrusionRole> + '_ {
        self.extrusion_roles.get_roles()
    }

    /// ViewerImpl.hpp:142.
    pub fn get_extrusion_role_estimated_time(&self, role: GCodeExtrusionRole) -> f32 {
        self.extrusion_roles.get_time(role, self.settings.time_mode)
    }

    /// ViewerImpl.hpp:147.
    pub fn get_travels_estimated_time(&self) -> f32 {
        self.travels_time[self.settings.time_mode.index()]
    }

    /// GCodeViewer.cpp:452-454, for the engine-selected property-window vertex.
    pub fn get_marker_time(&self, window_vertex: usize) -> crate::MarkerTime {
        crate::MarkerTime {
            elapsed_seconds: self.get_estimated_time_at(window_vertex),
            vertex_seconds: self
                .vertices
                .get(window_vertex)
                .map_or(0.0, |v| v.times[self.settings.time_mode.index()]),
        }
    }

    /// ViewerImpl.cpp:1363-1370.
    pub fn get_used_extruders_ids(&self) -> Vec<u8> {
        self.used_extruders.keys().copied().collect()
    }

    /// ViewerImpl.cpp:1373-1376.
    pub fn get_color_prints_count(&self, extruder_id: u8) -> usize {
        self.used_extruders.get(&extruder_id).map_or(0, Vec::len)
    }

    /// ViewerImpl.cpp:1379-1382, borrowing the neutral records without copying.
    pub fn get_color_prints(&self, extruder_id: u8) -> &[ColorPrint] {
        self.used_extruders
            .get(&extruder_id)
            .map_or(&[], Vec::as_slice)
    }

    pub fn is_option_visible(&self, option: OptionType) -> bool {
        self.settings.options_visibility[option.index()]
    }

    /// ViewerImpl.cpp:1419-1435.
    pub fn toggle_option_visibility(&mut self, option: OptionType) {
        let visible = &mut self.settings.options_visibility[option.index()];
        *visible = !*visible;
        self.settings.update_colors = true;
        self.settings.update_enabled_entities = true;
        let old_enabled_range = self.view_range.get_enabled();
        self.update_view_full_range();
        self.sync_visible_after_option_change(old_enabled_range);
    }

    fn sync_visible_after_option_change(&mut self, old_enabled_range: Interval) {
        let new_enabled_range = self.view_range.get_enabled();
        if old_enabled_range == new_enabled_range {
            return;
        }
        let visible_range = self.view_range.get_visible();
        if old_enabled_range == visible_range {
            self.view_range.set_visible_interval(new_enabled_range);
        } else if self.settings.top_layer_only_view_range && new_enabled_range[0] < visible_range[0]
        {
            self.view_range
                .set_visible(new_enabled_range[0], visible_range[1]);
        }
    }

    pub fn is_extrusion_role_visible(&self, role: GCodeExtrusionRole) -> bool {
        self.settings.extrusion_roles_visibility[role.index()]
    }

    /// ViewerImpl.cpp:1442-1448.
    pub fn toggle_extrusion_role_visibility(&mut self, role: GCodeExtrusionRole) {
        let visible = &mut self.settings.extrusion_roles_visibility[role.index()];
        *visible = !*visible;
        self.settings.update_colors = true;
        self.settings.update_enabled_entities = true;
        self.update_view_full_range();
    }

    /// Sets all extrusion role and option visibility flags, applying the
    /// per-toggle sequence so range clamping and visible-range syncing match
    /// one-at-a-time legend toggles.
    pub fn set_visibility(
        &mut self,
        extrusion_roles: [bool; GCodeExtrusionRole::COUNT],
        options: [bool; OptionType::COUNT],
    ) {
        for role in GCodeExtrusionRole::ALL {
            if self.is_extrusion_role_visible(role) != extrusion_roles[role.index()] {
                self.toggle_extrusion_role_visibility(role);
            }
        }
        for option in OptionType::ALL {
            if self.is_option_visible(option) != options[option.index()] {
                self.toggle_option_visibility(option);
            }
        }
    }

    pub fn is_top_layer_only_view_range(&self) -> bool {
        self.settings.top_layer_only_view_range
    }

    /// ViewerImpl.cpp:1342-1347.
    pub fn toggle_top_layer_only_view_range(&mut self) {
        self.settings.top_layer_only_view_range = !self.settings.top_layer_only_view_range;
        self.update_view_full_range();
        self.view_range
            .set_visible_interval(self.view_range.get_enabled());
        self.settings.update_enabled_entities = true;
    }

    pub fn get_layers_view_range(&self) -> Interval {
        self.layers.get_view_range()
    }

    /// ViewerImpl.cpp:1329-1340.
    pub fn set_layers_view_range(&mut self, min: usize, max: usize) {
        let last = self.layers.count().saturating_sub(1);
        self.layers.set_view_range(min.min(last), max.min(last));
        self.update_view_full_range();
        self.view_range
            .set_visible_interval(self.view_range.get_enabled());
        self.settings.update_enabled_entities = true;
    }

    pub fn get_view_full_range(&self) -> Interval {
        self.view_range.get_full()
    }

    pub fn get_view_enabled_range(&self) -> Interval {
        self.view_range.get_enabled()
    }

    pub fn get_view_visible_range(&self) -> Interval {
        self.view_range.get_visible()
    }

    /// ViewerImpl.cpp:1450-1459; the colors texture is `texture_colors`.
    pub fn set_view_visible_range(&mut self, min: usize, max: usize) {
        // force update of the full range, to avoid clamping the visible range with full old values
        // when calling m_view_range.set_visible()
        self.update_view_full_range();
        self.view_range.set_visible(min, max);
        self.update_enabled_entities();
    }

    /// ViewerImpl.hpp:132.
    pub fn get_current_vertex_id(&self) -> usize {
        self.view_range.get_visible()[1]
    }
}
