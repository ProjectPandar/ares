use super::{
    BeltBrimPlan, InstalledSupportLayer, OrderedExtrusionLayer, OrderingScope,
    PreparedPostClassicTraversal, ToolOrdering, collect_layers, finish_layers,
};
use crate::project_slice::gcode_emit::layers::Instance;

/// `GCode.cpp:3616,4640-4663`: sequential object traversal order sorted by
/// `(source_object_index, min source_instance)`.
pub(super) fn model_order(
    traversal: &PreparedPostClassicTraversal,
    instances: &[Vec<Instance>],
    object_count: usize,
) -> Vec<usize> {
    let mut order = (0..object_count).collect::<Vec<_>>();
    order.sort_by_key(|&object| {
        let source = traversal.objects[object]
            .predecessor
            .predecessor
            .predecessor
            .predecessor
            .object
            .identity()
            .0;
        let instance = instances
            .get(object)
            .and_then(|copies| copies.iter().map(|copy| copy.source_instance).min())
            .unwrap_or(usize::MAX);
        (source, instance)
    });
    order
}

/// Print.cpp:3683–3696: unsorted per-object constructor layers supply the
/// sorted unique print-wide and first-layer filament lists.
pub(in crate::project_slice::gcode_emit) fn slice_used_filaments(
    traversal: &PreparedPostClassicTraversal,
    objects: &[Vec<OrderedExtrusionLayer>],
    support: &[Vec<InstalledSupportLayer>],
    (brims, instances): (&[Option<BeltBrimPlan>], &[Vec<Instance>]),
) -> Result<(Vec<usize>, Vec<usize>), crate::SliceError> {
    let mut used = Vec::new();
    let mut first = Vec::new();
    for object in model_order(traversal, instances, objects.len()) {
        let layers = collect_layers(
            traversal,
            objects,
            support,
            brims,
            OrderingScope::Object {
                object,
                seed_extruder: None,
            },
        )?
        .layers;
        if let Some(layer) = layers.first() {
            first.extend(layer.extruders.iter().copied());
        }
        for layer in &layers {
            used.extend(layer.extruders.iter().copied());
        }
    }
    used.sort_unstable();
    used.dedup();
    first.sort_unstable();
    first.dedup();
    Ok((used, first))
}

/// GCode.cpp:4640–4663 seeds each object's ordering with the last printing tool.
pub(in crate::project_slice::gcode_emit) fn build(
    traversal: &PreparedPostClassicTraversal,
    objects: &[Vec<OrderedExtrusionLayer>],
    support: &[Vec<InstalledSupportLayer>],
    (brims, instances): (&[Option<BeltBrimPlan>], &[Vec<Instance>]),
) -> Result<Vec<ToolOrdering>, crate::SliceError> {
    let mut seed_extruder = None;
    let mut scoped = (0..objects.len()).map(|_| None).collect::<Vec<_>>();
    for object in model_order(traversal, instances, objects.len()) {
        let seeded = seed_extruder.is_some();
        let collected = collect_layers(
            traversal,
            objects,
            support,
            brims,
            OrderingScope::Object {
                object,
                seed_extruder,
            },
        )?;
        let ordering = finish_layers(traversal, collected, (true, seeded), None)?;
        if ordering.first_extruder.is_some() {
            seed_extruder = ordering.last_extruder();
        }
        scoped[object] = Some(ordering);
    }
    Ok(scoped
        .into_iter()
        .map(|ordering| ordering.expect("every print object is planned"))
        .collect())
}
