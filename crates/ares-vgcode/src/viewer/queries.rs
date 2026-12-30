// Ports rendering-neutral lifecycle, bounding-box, detected-options, time-mode,
// and query accessors of AGPL-licensed OrcaSlicer `src/libvgcode/src/ViewerImpl.cpp`
// (`:974-1010,1609-1618,1643-1671`) and `ViewerImpl.hpp` (`:130-198`).

use super::ViewerImpl;
use crate::{AABox, GCodeExtrusionRole, MoveType, OptionType, PathVertex, TimeMode};

/// Default move-type filter of `ViewerImpl::get_bounding_box` (`ViewerImpl.hpp:152-156`).
pub const DEFAULT_BOUNDING_BOX_MOVE_TYPES: [MoveType; 10] = [
    MoveType::Retract,
    MoveType::Unretract,
    MoveType::Seam,
    MoveType::ToolChange,
    MoveType::ColorChange,
    MoveType::PausePrint,
    MoveType::CustomGCode,
    MoveType::Travel,
    MoveType::Wipe,
    MoveType::Extrude,
];

/// Default extrusion-role filter of `ViewerImpl::get_extrusion_bounding_box`
/// (`ViewerImpl.hpp:157-164`).
pub const DEFAULT_EXTRUSION_BOUNDING_BOX_ROLES: [GCodeExtrusionRole; 19] = [
    GCodeExtrusionRole::Perimeter,
    GCodeExtrusionRole::ExternalPerimeter,
    GCodeExtrusionRole::OverhangPerimeter,
    GCodeExtrusionRole::InternalInfill,
    GCodeExtrusionRole::SolidInfill,
    GCodeExtrusionRole::TopSolidInfill,
    GCodeExtrusionRole::Ironing,
    GCodeExtrusionRole::BridgeInfill,
    GCodeExtrusionRole::GapFill,
    GCodeExtrusionRole::Skirt,
    GCodeExtrusionRole::SupportMaterial,
    GCodeExtrusionRole::SupportMaterialInterface,
    GCodeExtrusionRole::WipeTower,
    GCodeExtrusionRole::Custom,
    GCodeExtrusionRole::BottomSurface,
    GCodeExtrusionRole::InternalBridgeInfill,
    GCodeExtrusionRole::Brim,
    GCodeExtrusionRole::SupportTransition,
    GCodeExtrusionRole::Mixed,
];

impl ViewerImpl {
    /// `ViewerImpl::reset` (`ViewerImpl.cpp:974-1010`): releases all loaded
    /// toolpath data and caches.
    pub fn reset(&mut self) {
        self.layers.reset();
        self.view_range.reset();
        self.extrusion_roles.reset();
        self.ranges.reset();
        self.options.clear();
        self.tool_colors.clear();
        self.color_print_colors.clear();
        self.used_extruders.clear();
        self.total_time = [0.0; TimeMode::COUNT];
        self.travels_time = [0.0; TimeMode::COUNT];
        self.vertices = Vec::new();
        self.vertices_colors = Vec::new();
        self.has_translucent_colors = false;
        self.enabled_translucent_segments_count = 0;
        self.layer_start_times = Vec::new();
        self.layer_first_vertex = Vec::new();
        self.monotonic_layers = false;
        self.valid_lines = Vec::new();
        self.enabled_segments = Vec::new();
        self.enabled_options = Vec::new();
        self.settings_used_for_ranges = None;
        self.settings.update_colors = true;
        self.settings.update_enabled_entities = true;
    }

    /// `ViewerImpl::is_spiral_vase_mode` (`ViewerImpl.hpp:130`).
    pub fn is_spiral_vase_mode(&self) -> bool {
        self.settings.spiral_vase_mode
    }

    /// `ViewerImpl::get_time_modes` (`ViewerImpl.cpp:1609-1618`).
    pub fn get_time_modes(&self) -> Vec<TimeMode> {
        [TimeMode::Normal, TimeMode::Stealth]
            .into_iter()
            .filter(|mode| {
                let sum: f32 = self
                    .vertices
                    .iter()
                    .fold(0.0, |acc, v| acc + v.times[mode.index()]);
                sum > 0.0
            })
            .collect()
    }

    /// `ViewerImpl::get_layers_count` (`ViewerImpl.hpp:134`).
    pub fn get_layers_count(&self) -> usize {
        self.layers.count()
    }

    /// `ViewerImpl::get_layer_z` (`ViewerImpl.hpp:135`).
    pub fn get_layer_z(&self, layer_id: usize) -> f32 {
        self.layers.get_layer_z(layer_id)
    }

    /// `ViewerImpl::get_layers_zs` (`ViewerImpl.hpp:136`).
    pub fn get_layers_zs(&self) -> Vec<f32> {
        self.layers.get_zs()
    }

    /// `ViewerImpl::get_layer_id_at` (`ViewerImpl.hpp:138`).
    pub fn get_layer_id_at(&self, z: f32) -> usize {
        self.layers.get_layer_id_at(z)
    }

    /// `ViewerImpl::get_layers_estimated_times` (`ViewerImpl.hpp:191`).
    pub fn get_layers_estimated_times(&self) -> Vec<f32> {
        self.layers.get_times(self.settings.time_mode)
    }

    /// `ViewerImpl::get_used_extruders_count` (`ViewerImpl.hpp:140`).
    pub fn get_used_extruders_count(&self) -> usize {
        self.used_extruders.len()
    }

    /// `ViewerImpl::get_vertices_count` (`ViewerImpl.hpp:173`).
    pub fn get_vertices_count(&self) -> usize {
        self.vertices.len()
    }

    /// `ViewerImpl::get_vertex_at` (`ViewerImpl.hpp:176-178`, `PathVertex.cpp:10`).
    pub fn get_vertex_at(&self, id: usize) -> PathVertex {
        self.vertices.get(id).cloned().unwrap_or_default()
    }

    /// `ViewerImpl::get_current_vertex` (`ViewerImpl.hpp:174`).
    pub fn get_current_vertex(&self) -> PathVertex {
        self.get_vertex_at(self.get_current_vertex_id())
    }

    /// `GCodeViewer::can_export_toolpaths` (`GCodeViewer.cpp:2589-2598`): whether the
    /// current visible range contains an extrusion vertex.
    pub fn can_export_toolpaths(&self) -> bool {
        let visible = self.view_range.get_visible();
        (visible[0]..=visible[1])
            .any(|i| self.vertices.get(i).is_some_and(PathVertex::is_extrusion))
    }

    /// `ViewerImpl::get_extrusion_roles_count` (`ViewerImpl.hpp:183`).
    pub fn get_extrusion_roles_count(&self) -> usize {
        self.extrusion_roles.get_roles_count()
    }

    /// `ViewerImpl::get_options_count` (`ViewerImpl.hpp:187`).
    pub fn get_options_count(&self) -> usize {
        self.options.len()
    }

    /// `ViewerImpl::get_options` (`ViewerImpl.hpp:188`).
    pub fn get_options(&self) -> &[OptionType] {
        &self.options
    }

    /// `ViewerImpl::get_bounding_box` (`ViewerImpl.cpp:1643-1656`).
    pub fn get_bounding_box(&self, types: &[MoveType]) -> AABox {
        accumulate_box(
            self.vertices
                .iter()
                .filter(|v| types.contains(&v.move_type)),
        )
    }

    /// `ViewerImpl::get_extrusion_bounding_box` (`ViewerImpl.cpp:1658-1671`).
    pub fn get_extrusion_bounding_box(&self, roles: &[GCodeExtrusionRole]) -> AABox {
        accumulate_box(
            self.vertices
                .iter()
                .filter(|v| v.is_extrusion() && roles.contains(&v.role)),
        )
    }
}

fn accumulate_box<'a>(vertices: impl Iterator<Item = &'a PathVertex>) -> AABox {
    let mut min = [f32::MAX; 3];
    let mut max = [-f32::MAX; 3];
    for v in vertices {
        for j in 0..3 {
            min[j] = min[j].min(v.position[j]);
            max[j] = max[j].max(v.position[j]);
        }
    }
    [min, max]
}
