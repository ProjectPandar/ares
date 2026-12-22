use super::super::raft_schedule;
use super::Schedule;
use crate::project_slice::perimeters::classic::traversal::PreparedPostClassicTraversal;

impl Schedule {
    // PrintObject::simplify_support_extrusion_path precedes conflict checking.
    pub(in crate::project_slice::gcode_emit) fn simplify_raft(
        &mut self,
        traversal: &PreparedPostClassicTraversal,
    ) {
        if let Some(raft) = &mut self.raft {
            raft_schedule::simplify_layers(traversal, &mut raft.layers);
        }
    }
}
