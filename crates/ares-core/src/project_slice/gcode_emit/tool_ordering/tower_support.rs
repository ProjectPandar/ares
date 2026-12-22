use super::{LayerTools, ToolOrdering};
use crate::project_slice::support_material::InstalledSupportLayer;

impl ToolOrdering {
    /// `Print.cpp:5257-5289`: install a synthetic support layer for every
    /// tower-only entry, not only the first contiguous run.
    pub(in crate::project_slice::gcode_emit) fn install_tower_support_layers(
        &mut self,
        support: &mut [Vec<InstalledSupportLayer>],
    ) {
        if self.tower_type.is_none() {
            return;
        }
        let tower_only =
            |layer: &LayerTools| layer.has_wipe_tower && !layer.has_object && !layer.has_support;
        // Upstream deliberately installs these in Print::objects().front().
        let first = support.first_mut().expect("active print has an object");
        for index in 0..self.layers.len() {
            if !tower_only(&self.layers[index]) {
                continue;
            }
            let previous_z = if index == 0 {
                0.0
            } else {
                self.layers[index - 1].print_z
            };
            let layer = &mut self.layers[index];
            layer.has_support = true;
            if first
                .iter()
                .any(|support| (support.print_z - layer.print_z).abs() < 1e-4)
            {
                continue;
            }
            let insert = first.partition_point(|support| support.print_z < layer.print_z - 1e-4);
            first.insert(
                insert,
                InstalledSupportLayer::for_wipe_tower(layer.print_z, layer.print_z - previous_z),
            );
        }
    }
}
