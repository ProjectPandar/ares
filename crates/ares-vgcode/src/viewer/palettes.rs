// Ports the mutable role, option, tool, color-print, and color-range palette
// accessors of AGPL-licensed OrcaSlicer `src/libvgcode/src/ViewerImpl.cpp`
// (`:1844-1935`) and `ViewerImpl.hpp` (`:193-210`).

use super::ViewerImpl;
use super::colors::{DEFAULT_EXTRUSION_ROLES_COLORS, DEFAULT_OPTIONS_COLORS};
use crate::{Color, GCodeExtrusionRole, OptionType, Palette, PaletteWithAlpha, ViewType};

/// Mutable per-viewer role and option color tables initialized from upstream
/// defaults (`ViewerImpl.cpp:768-772`).
#[derive(Clone, Debug)]
pub(super) struct ViewerPalettes {
    pub(super) extrusion_roles: [Color; GCodeExtrusionRole::COUNT],
    pub(super) options: [Color; OptionType::COUNT],
}

impl Default for ViewerPalettes {
    fn default() -> Self {
        Self {
            extrusion_roles: DEFAULT_EXTRUSION_ROLES_COLORS,
            options: DEFAULT_OPTIONS_COLORS,
        }
    }
}

impl ViewerImpl {
    /// `ViewerImpl::get_tool_colors_count` (`ViewerImpl.hpp:193`).
    pub fn get_tool_colors_count(&self) -> usize {
        self.tool_colors.len()
    }

    /// `ViewerImpl::get_tool_colors` (`ViewerImpl.hpp:194`).
    pub fn get_tool_colors(&self) -> &PaletteWithAlpha {
        &self.tool_colors
    }

    /// `ViewerImpl::set_tool_colors` (`ViewerImpl.cpp:1844-1848`).
    pub fn set_tool_colors(&mut self, colors: PaletteWithAlpha) {
        self.tool_colors = colors;
        self.settings.update_colors = true;
    }

    /// `ViewerImpl::get_color_print_colors_count` (`ViewerImpl.hpp:197`).
    pub fn get_color_print_colors_count(&self) -> usize {
        self.color_print_colors.len()
    }

    /// `ViewerImpl::get_color_print_colors` (`ViewerImpl.hpp:198`).
    pub fn get_color_print_colors(&self) -> &PaletteWithAlpha {
        &self.color_print_colors
    }

    /// `ViewerImpl::set_color_print_colors` (`ViewerImpl.cpp:1850-1854`).
    pub fn set_color_print_colors(&mut self, colors: PaletteWithAlpha) {
        self.color_print_colors = colors;
        self.settings.update_colors = true;
    }

    /// `ViewerImpl::get_extrusion_role_color` (`ViewerImpl.cpp:1856-1859`).
    pub fn get_extrusion_role_color(&self, role: GCodeExtrusionRole) -> Color {
        self.palettes.extrusion_roles[role.index()]
    }

    /// `ViewerImpl::set_extrusion_role_color` (`ViewerImpl.cpp:1861-1865`).
    pub fn set_extrusion_role_color(&mut self, role: GCodeExtrusionRole, color: Color) {
        self.palettes.extrusion_roles[role.index()] = color;
        self.settings.update_colors = true;
    }

    /// `ViewerImpl::reset_default_extrusion_roles_colors` (`ViewerImpl.cpp:1867-1870`).
    pub fn reset_default_extrusion_roles_colors(&mut self) {
        self.palettes.extrusion_roles = DEFAULT_EXTRUSION_ROLES_COLORS;
        self.settings.update_colors = true;
    }

    /// `ViewerImpl::get_option_color` (`ViewerImpl.cpp:1872-1875`).
    pub fn get_option_color(&self, option: OptionType) -> Color {
        self.palettes.options[option.index()]
    }

    /// `ViewerImpl::set_option_color` (`ViewerImpl.cpp:1877-1881`).
    pub fn set_option_color(&mut self, option: OptionType, color: Color) {
        self.palettes.options[option.index()] = color;
        self.settings.update_colors = true;
    }

    /// `ViewerImpl::reset_default_options_colors` (`ViewerImpl.cpp:1883-1886`).
    pub fn reset_default_options_colors(&mut self) {
        self.palettes.options = DEFAULT_OPTIONS_COLORS;
        self.settings.update_colors = true;
    }

    /// `ViewerImpl::set_color_range_palette` (`ViewerImpl.cpp:1911-1931`).
    pub fn set_color_range_palette(&mut self, view_type: ViewType, palette: Palette) {
        self.ranges.set_palette(view_type, palette);
        self.settings.update_colors = true;
    }
}
