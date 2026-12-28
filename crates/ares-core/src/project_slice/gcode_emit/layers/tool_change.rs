//! Tower/layer setup before a tool bucket emits (GCode.cpp:7507-7568).

use super::schedule::LayerToPrint;
use crate::project_slice::{
    gcode_emit::{motion, tool_ordering::LayerTools},
    perimeters::classic::traversal::PreparedPostClassicTraversal,
    support_material::InstalledSupportLayer,
};

#[expect(
    clippy::too_many_arguments,
    reason = "keeps layer tool-change inputs explicit"
)]
pub(super) fn prepare(
    state: &mut motion::EmitState,
    traversal: &PreparedPostClassicTraversal,
    entries: &[LayerToPrint],
    support_layers: &[Vec<InstalledSupportLayer>],
    layer_tools: &LayerTools,
    group_z: f64,
    last_tool: Option<usize>,
    tools: impl Iterator<Item = usize>,
) -> Result<(bool, bool), crate::SliceError> {
    let has_tower = layer_tools.has_wipe_tower && state.wipe_tower.is_some();
    if has_tower {
        state.type2_entry_z = super::group::leading_print_z(traversal, entries, support_layers)
            .unwrap_or(group_z)
            + state.options.z_offset;
        state.wipe_tower.as_mut().unwrap().next_layer();
    }
    let mut layer_toolchange = false;
    for tool in tools {
        let needs = !state.extruder_selected || state.extruders.active_id() != tool;
        let tower = has_tower
            && state.wipe_tower.as_ref().unwrap().has_gcode(
                needs,
                Some(tool) == last_tool,
                traversal,
            )?;
        layer_toolchange |= tower || (!has_tower && needs);
    }
    Ok((has_tower, layer_toolchange))
}
