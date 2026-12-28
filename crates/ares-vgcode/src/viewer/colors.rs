// Ports the color part of AGPL-licensed OrcaSlicer `src/libvgcode/src/ViewerImpl.cpp`:
// default colors (`:283-317`), `update_colors` (`:1261-1287`), `set_view_type`
// (`:1313-1317`), `update_colors_texture` (`:1227-1245`), `get_vertex_color` (`:1467-1553`), `get_color_range`
// (`:1599-1621`) and `update_color_ranges` (`:1817-1878`).

use super::ViewerImpl;
use crate::{
    Color, ColorRange, ColorRangeType, ColorWithAlpha, DUMMY_COLOR, DUMMY_COLOR_WITH_ALPHA,
    GCodeExtrusionRole, MoveType, OptionType, Palette, PathVertex, ViewType,
    color_range::round_to_bin, move_type_to_option,
};

/// `DEFAULT_EXTRUSION_ROLES_COLORS` (`ViewerImpl.cpp:283-305`).
pub const DEFAULT_EXTRUSION_ROLES_COLORS: [Color; GCodeExtrusionRole::COUNT] = [
    [230, 179, 179],
    [255, 230, 77],
    [255, 125, 56],
    [31, 31, 255],
    [176, 48, 41],
    [150, 84, 204],
    [240, 64, 64],
    [255, 140, 105],
    [77, 128, 186],
    [255, 255, 255],
    [0, 135, 110],
    [0, 255, 0],
    [0, 128, 0],
    [179, 227, 171],
    [94, 209, 148],
    [102, 92, 199],
    [77, 128, 186],
    [0, 59, 110],
    [0, 64, 0],
    [128, 128, 128],
];

/// `DEFAULT_OPTIONS_COLORS` (`ViewerImpl.cpp:307-317`).
pub const DEFAULT_OPTIONS_COLORS: [Color; OptionType::COUNT] = [
    [56, 72, 155],
    [255, 255, 0],
    [205, 34, 214],
    [73, 173, 207],
    [230, 230, 230],
    [193, 190, 99],
    [218, 148, 139],
    [82, 240, 131],
    [226, 210, 67],
];

/// `ViewerImpl` color range members (`ViewerImpl.hpp:285-302`).
#[derive(Clone, Debug)]
pub(super) struct ColorRanges {
    height: ColorRange,
    width: ColorRange,
    speed: ColorRange,
    actual_speed: ColorRange,
    fan_speed: ColorRange,
    temperature: ColorRange,
    pressure_advance: ColorRange,
    acceleration: ColorRange,
    jerk: ColorRange,
    volumetric_rate: ColorRange,
    actual_volumetric_rate: ColorRange,
    /// Linear, logarithmic.
    layer_time: [ColorRange; ColorRangeType::COUNT],
}

impl Default for ColorRanges {
    fn default() -> Self {
        let linear = ColorRange::new(ColorRangeType::Linear);
        Self {
            height: linear.clone(),
            width: linear.clone(),
            speed: linear.clone(),
            actual_speed: linear.clone(),
            fan_speed: linear.clone(),
            temperature: linear.clone(),
            pressure_advance: linear.clone(),
            acceleration: linear.clone(),
            jerk: linear.clone(),
            volumetric_rate: linear.clone(),
            actual_volumetric_rate: linear.clone(),
            layer_time: [linear, ColorRange::new(ColorRangeType::Logarithmic)],
        }
    }
}

impl ColorRanges {
    pub(super) fn reset(&mut self) {
        let [linear, log] = &mut self.layer_time;
        for range in [
            &mut self.width,
            &mut self.height,
            &mut self.speed,
            &mut self.actual_speed,
            &mut self.fan_speed,
            &mut self.temperature,
            &mut self.pressure_advance,
            &mut self.acceleration,
            &mut self.jerk,
            &mut self.volumetric_rate,
            &mut self.actual_volumetric_rate,
            linear,
            log,
        ] {
            range.reset();
        }
    }

    /// The extrusion branch of `update_color_ranges` (`ViewerImpl.cpp:1845-1857`).
    fn update_extrusion(&mut self, v: &PathVertex, custom_visible: bool) {
        self.height.update(round_to_bin(v.height));
        if !v.is_custom_gcode() || custom_visible {
            self.width.update(round_to_bin(v.width));
            self.volumetric_rate
                .update(round_to_bin(v.volumetric_rate()));
            self.actual_volumetric_rate
                .update(round_to_bin(v.actual_volumetric_rate()));
        }
        self.fan_speed.update(round_to_bin(v.fan_speed));
        self.temperature.update(round_to_bin(v.temperature));
        if v.pressure_advance >= 0.0 {
            self.pressure_advance.update(v.pressure_advance);
        }
    }

    /// `ViewerImpl::set_color_range_palette` (`ViewerImpl.cpp:1911-1931`).
    pub(super) fn set_palette(&mut self, view_type: ViewType, palette: Palette) {
        let target = match view_type {
            ViewType::Height => &mut self.height,
            ViewType::Width => &mut self.width,
            ViewType::Speed => &mut self.speed,
            ViewType::ActualSpeed => &mut self.actual_speed,
            ViewType::FanSpeed => &mut self.fan_speed,
            ViewType::Temperature => &mut self.temperature,
            ViewType::PressureAdvance => &mut self.pressure_advance,
            ViewType::Acceleration => &mut self.acceleration,
            ViewType::Jerk => &mut self.jerk,
            ViewType::VolumetricFlowRate => &mut self.volumetric_rate,
            ViewType::ActualVolumetricFlowRate => &mut self.actual_volumetric_rate,
            ViewType::LayerTimeLinear => &mut self.layer_time[0],
            ViewType::LayerTimeLogarithmic => &mut self.layer_time[1],
            ViewType::Summary | ViewType::FeatureType | ViewType::ColorPrint | ViewType::Tool => {
                return;
            }
        };
        target.set_palette(palette);
    }
}

impl ViewerImpl {
    pub fn get_view_type(&self) -> ViewType {
        self.settings.view_type
    }

    pub fn set_view_type(&mut self, view_type: ViewType) {
        self.settings.view_type = view_type;
        self.settings.update_colors = true;
    }

    /// Per-vertex RGBA colors for the current view, recomputed as `render` does
    /// when `update_colors` is set (`ViewerImpl.cpp:1462-1514`).
    pub fn colors(&mut self) -> &[ColorWithAlpha] {
        if self.settings.update_colors {
            self.update_colors();
        }
        &self.vertices_colors
    }

    /// `update_colors` (`ViewerImpl.cpp:1462-1501`).
    pub(super) fn update_colors(&mut self) {
        // ViewerImpl.cpp:1465-1474: ensure tool_colors covers max used extruder id.
        if let Some((&max, _)) = self.used_extruders.last_key_value() {
            let len = self.tool_colors.len().max(usize::from(max) + 1);
            self.tool_colors.resize(len, DUMMY_COLOR_WITH_ALPHA);
        }
        self.update_color_ranges();
        let had_translucent = self.has_translucent_colors;
        self.has_translucent_colors = false;
        let mut colors = std::mem::take(&mut self.vertices_colors);
        colors.clear();
        colors.reserve(self.vertices.len());
        let mut has_translucent = false;
        for v in &self.vertices {
            let color = self.get_vertex_color(v);
            let alpha = self.get_vertex_alpha(v);
            has_translucent |= alpha < 255;
            colors.push([color[0], color[1], color[2], alpha]);
        }
        self.vertices_colors = colors;
        self.has_translucent_colors = has_translucent;
        self.settings.update_colors = false;
        // ORCA: the enabled segments are sorted by opacity (`ViewerImpl.cpp:1498-1500`).
        if had_translucent || self.has_translucent_colors {
            self.settings.update_enabled_entities = true;
        }
    }

    /// `get_vertex_alpha` (`ViewerImpl.cpp:1826-1843`): only extrusions colored
    /// by filament can be translucent.
    pub fn get_vertex_alpha(&self, v: &PathVertex) -> u8 {
        if !self.settings.translucent_filaments || !v.is_extrusion() {
            return 255;
        }
        match self.settings.view_type {
            ViewType::Tool => self
                .tool_colors
                .get(usize::from(v.extruder_id))
                .map_or(255, |c| c[3]),
            ViewType::Summary | ViewType::ColorPrint => {
                if self
                    .layers
                    .layer_contains_colorprint_options(v.layer_id as usize)
                    || self.color_print_colors.is_empty()
                {
                    255
                } else {
                    self.color_print_colors[usize::from(v.color_id) % self.color_print_colors.len()]
                        [3]
                }
            }
            _ => 255,
        }
    }

    /// `get_vertex_color` (`ViewerImpl.cpp:1467-1553`).
    pub fn get_vertex_color(&self, v: &PathVertex) -> Color {
        if v.move_type == MoveType::Noop {
            return DUMMY_COLOR;
        }
        let view_type = self.settings.view_type;
        let speed_view = matches!(
            view_type,
            ViewType::Speed | ViewType::ActualSpeed | ViewType::Acceleration | ViewType::Jerk
        );
        if (v.is_wipe() && !speed_view) || v.is_option() {
            return self.move_option_color(v.move_type);
        }
        let ranges = &self.ranges;
        let extrusion = |range: &ColorRange, value: f32| {
            if v.is_travel() {
                self.move_option_color(v.move_type)
            } else {
                range.get_color_at(value)
            }
        };
        let layer_time = || {
            self.layers
                .get_layer_time(self.settings.time_mode, v.layer_id as usize)
        };
        match view_type {
            ViewType::FeatureType if v.is_travel() => self.move_option_color(v.move_type),
            ViewType::FeatureType => self.palettes.extrusion_roles[v.role.index()],
            ViewType::Height => extrusion(&ranges.height, v.height),
            ViewType::Width => extrusion(&ranges.width, v.width),
            ViewType::Speed => ranges.speed.get_color_at(v.feedrate),
            ViewType::ActualSpeed => ranges.actual_speed.get_color_at(v.actual_feedrate),
            ViewType::FanSpeed => extrusion(&ranges.fan_speed, v.fan_speed),
            ViewType::Temperature => extrusion(&ranges.temperature, v.temperature),
            ViewType::PressureAdvance => extrusion(&ranges.pressure_advance, v.pressure_advance),
            ViewType::Acceleration => ranges.acceleration.get_color_at(v.acceleration),
            ViewType::Jerk => ranges.jerk.get_color_at(v.jerk),
            ViewType::VolumetricFlowRate => extrusion(&ranges.volumetric_rate, v.volumetric_rate()),
            ViewType::ActualVolumetricFlowRate => {
                extrusion(&ranges.actual_volumetric_rate, v.actual_volumetric_rate())
            }
            ViewType::LayerTimeLinear => extrusion(&ranges.layer_time[0], layer_time()),
            ViewType::LayerTimeLogarithmic => extrusion(&ranges.layer_time[1], layer_time()),
            ViewType::Tool => self
                .tool_colors
                .get(usize::from(v.extruder_id))
                .map_or(DUMMY_COLOR, |c| [c[0], c[1], c[2]]),
            ViewType::Summary | ViewType::ColorPrint => {
                // An empty palette (no colors passed to the slice) has no color to pick.
                if self
                    .layers
                    .layer_contains_colorprint_options(v.layer_id as usize)
                    || self.color_print_colors.is_empty()
                {
                    DUMMY_COLOR
                } else {
                    let c = self.color_print_colors
                        [usize::from(v.color_id) % self.color_print_colors.len()];
                    [c[0], c[1], c[2]]
                }
            }
        }
    }

    fn move_option_color(&self, move_type: MoveType) -> Color {
        move_type_to_option(move_type)
            .map_or(DUMMY_COLOR, |option| self.palettes.options[option.index()])
    }

    /// `get_color_range` (`ViewerImpl.cpp:1599-1621`); `None` for the view
    /// types without a range (upstream `DUMMY_COLOR_RANGE`).
    pub fn get_color_range(&self, view_type: ViewType) -> Option<&ColorRange> {
        let ranges = &self.ranges;
        Some(match view_type {
            ViewType::Height => &ranges.height,
            ViewType::Width => &ranges.width,
            ViewType::Speed => &ranges.speed,
            ViewType::ActualSpeed => &ranges.actual_speed,
            ViewType::FanSpeed => &ranges.fan_speed,
            ViewType::Temperature => &ranges.temperature,
            ViewType::PressureAdvance => &ranges.pressure_advance,
            ViewType::Acceleration => &ranges.acceleration,
            ViewType::Jerk => &ranges.jerk,
            ViewType::VolumetricFlowRate => &ranges.volumetric_rate,
            ViewType::ActualVolumetricFlowRate => &ranges.actual_volumetric_rate,
            ViewType::LayerTimeLinear => &ranges.layer_time[0],
            ViewType::LayerTimeLogarithmic => &ranges.layer_time[1],
            ViewType::Summary | ViewType::FeatureType | ViewType::ColorPrint | ViewType::Tool => {
                return None;
            }
        })
    }

    /// `update_color_ranges` (`ViewerImpl.cpp:1817-1878`), cached on the
    /// role and option visibility used last time.
    fn update_color_ranges(&mut self) {
        if self.settings_used_for_ranges.as_ref().is_some_and(|used| {
            used.time_mode == self.settings.time_mode
                && used.extrusion_roles_visibility == self.settings.extrusion_roles_visibility
                && used.options_visibility == self.settings.options_visibility
        }) {
            return;
        }
        let ranges = &mut self.ranges;
        let settings = &self.settings;
        ranges.reset();
        let custom_visible =
            settings.extrusion_roles_visibility[GCodeExtrusionRole::Custom.index()];
        let travels = settings.options_visibility[OptionType::Travels.index()];
        let wipes = settings.options_visibility[OptionType::Wipes.index()];
        for v in &self.vertices {
            if v.is_extrusion() {
                ranges.update_extrusion(v, custom_visible);
            }
            if (v.is_travel() && travels) || (v.is_wipe() && wipes) || v.is_extrusion() {
                ranges.speed.update(v.feedrate);
                ranges.actual_speed.update(v.actual_feedrate);
                ranges.acceleration.update(v.acceleration);
                ranges.jerk.update(v.jerk);
            }
        }
        let [linear, log] = &mut ranges.layer_time;
        for t in self.layers.iter_times(settings.time_mode) {
            linear.update(t);
            log.update(t);
        }
        self.settings_used_for_ranges = Some(self.settings.clone());
    }
}
