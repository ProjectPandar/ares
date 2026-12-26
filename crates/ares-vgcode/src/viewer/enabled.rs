// Ports `update_enabled_entities` (`:1130-1215`) and the `valid_lines_bitset`
// part of `extract_pos_and_or_hwa` (`:911-943`) of AGPL-licensed OrcaSlicer
// `src/libvgcode/src/ViewerImpl.cpp`.

use super::ViewerImpl;
use crate::{OptionType, move_type_to_option};

impl ViewerImpl {
    /// Vertex ids of the enabled segments (`i -> i + 1`), refreshed as
    /// `apply_pending_updates` does (`ViewerImpl.cpp:1496-1507`): colors first,
    /// then enabled entities partitioned opaque-first / translucent-last.
    pub fn enabled_segments(&mut self) -> &[u32] {
        self.apply_pending_updates();
        &self.enabled_segments
    }

    /// Vertex ids of the enabled option markers.
    pub fn enabled_options(&mut self) -> &[u32] {
        self.apply_pending_updates();
        &self.enabled_options
    }

    /// Count of trailing translucent entries in `enabled_segments()`
    /// (`ViewerImpl.cpp:1357-1368`).
    pub fn enabled_translucent_segments_count(&mut self) -> usize {
        self.apply_pending_updates();
        self.enabled_translucent_segments_count
    }

    /// `ViewerImpl::has_translucent_toolpaths` (`ViewerImpl.hpp:81`).
    pub fn has_translucent_toolpaths(&mut self) -> bool {
        self.enabled_translucent_segments_count() > 0
    }

    /// `ViewerImpl::apply_pending_updates` (`ViewerImpl.cpp:1496-1507`):
    /// flushes dirty color ranges/colors before enabled-entity partitioning.
    pub fn apply_pending_updates(&mut self) {
        // ORCA: colors first, which decide the opacity order of enabled segments.
        if self.settings.update_colors {
            self.update_colors();
        }
        if self.settings.update_enabled_entities {
            self.update_enabled_entities();
        }
    }

    /// `update_enabled_entities` (`ViewerImpl.cpp:1310-1371`).
    pub(super) fn update_enabled_entities(&mut self) {
        if self.settings.update_colors {
            self.update_colors();
        }
        self.settings.update_enabled_entities = false;
        self.enabled_segments.clear();
        self.enabled_options.clear();
        self.enabled_translucent_segments_count = 0;
        if self.vertices.is_empty() {
            return;
        }
        let mut range = self.view_range.get_visible();
        // when top layer only visualization is enabled, we need to render
        // all the toolpaths in the other layers as grayed, so extend the range
        // to contain them
        if self.settings.top_layer_only_view_range {
            range[0] = self.view_range.get_full()[0];
        }
        // to show the options at the current tool marker position we need to extend the range by one extra step
        if self.vertices[range[1]].is_option() && range[1] < self.vertices.len() - 1 {
            range[1] += 1;
        }
        if self.settings.spiral_vase_mode {
            // when spiral vase mode is enabled and only one layer is shown, extend the range by one step
            let layers_range = self.layers.get_view_range();
            if layers_range[0] > 0 && layers_range[0] == layers_range[1] && range[0] < range[1] {
                range[0] = range[0].saturating_sub(1);
            }
        }
        for i in range[0]..range[1] {
            let v = &self.vertices[i];
            if !self.valid_lines[i] && !v.is_option() {
                continue;
            }
            let visible = if v.is_travel() {
                self.is_option_visible(OptionType::Travels)
            } else if v.is_wipe() {
                self.is_option_visible(OptionType::Wipes)
            } else if v.is_option() {
                move_type_to_option(v.move_type)
                    .is_some_and(|option| self.is_option_visible(option))
            } else {
                v.is_extrusion() && self.is_extrusion_role_visible(v.role)
            };
            if !visible {
                continue;
            }
            if v.is_option() {
                self.enabled_options.push(i as u32);
            } else {
                self.enabled_segments.push(i as u32);
            }
        }
        // ORCA: stably partition opaque segments first and translucent last,
        // preserving print order in both halves (`ViewerImpl.cpp:1364-1368`).
        if self.has_translucent_colors {
            self.partition_translucent();
        }
    }

    fn partition_translucent(&mut self) {
        let (opaque, translucent): (Vec<u32>, Vec<u32>) = self
            .enabled_segments
            .drain(..)
            .partition(|&id| self.vertices_colors[id as usize][3] == 255);
        self.enabled_translucent_segments_count = translucent.len();
        self.enabled_segments.extend(opaque);
        self.enabled_segments.extend(translucent);
    }
}
