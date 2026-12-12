use super::{
    BeltBrimPlan, InstalledSupportLayer, OrderedExtrusionLayer, OrderingScope,
    PreparedPostClassicTraversal, RaftSchedule, ToolOrdering, collect_layers, finish_layers,
};

/// GCode.cpp:4640–4663 seeds each object's ordering with the last printing tool.
pub(in crate::project_slice::gcode_emit) fn build(
    traversal: &PreparedPostClassicTraversal,
    objects: &[Vec<OrderedExtrusionLayer>],
    support: &[Vec<InstalledSupportLayer>],
    (raft, brims): (Option<&RaftSchedule>, &[Option<BeltBrimPlan>]),
) -> Result<Vec<ToolOrdering>, crate::SliceError> {
    let mut seed_extruder = None;
    (0..objects.len())
        .map(|object| {
            let seeded = seed_extruder.is_some();
            let (layers, bottom_z, max_height) = collect_layers(
                traversal,
                objects,
                support,
                (raft, brims),
                OrderingScope::Object {
                    object,
                    seed_extruder,
                },
            )?;
            let ordering = finish_layers(traversal, layers, bottom_z, max_height, (true, seeded))?;
            if ordering.first_extruder.is_some() {
                seed_extruder = ordering.last_extruder();
            }
            Ok(ordering)
        })
        .collect()
}
