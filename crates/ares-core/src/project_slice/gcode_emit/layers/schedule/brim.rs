use super::super::super::tool_ordering::LayerTools;
use super::Schedule;

impl Schedule {
    /// `Print.cpp:3789-3819`: resolved 0-based first-layer extruders for brim generation.
    pub(in crate::project_slice::gcode_emit) fn brim_print_extruders(&self) -> Vec<usize> {
        let Some(&(first_z, _)) = self.merged.first() else {
            return Vec::new();
        };
        if self.process_orderings.is_empty() {
            if self.tool_ordering.layers.is_empty() {
                return Vec::new();
            }
            return self.tool_ordering.tools_for_layer(first_z).to_vec();
        }
        let mut extruders = Vec::new();
        for copy in &self.process_orderings {
            let ordering = copy.plan.resolve(&self.scoped_orderings);
            if ordering.first_extruder.is_some() && !ordering.layers.is_empty() {
                extruders.extend_from_slice(ordering.tools_for_layer(first_z));
            }
        }
        extruders
    }

    /// `Print.cpp:3824-3842`: first-layer layer tools for brim owner matching.
    pub(in crate::project_slice::gcode_emit) fn brim_layer_tools(
        &self,
        object_index: usize,
    ) -> Option<&LayerTools> {
        if self.process_orderings.is_empty() {
            return self.tool_ordering.layers.first();
        }
        self.process_orderings
            .iter()
            .rev()
            .find(|copy| copy.object == object_index)
            .and_then(|copy| copy.plan.resolve(&self.scoped_orderings).layers.first())
    }
}
