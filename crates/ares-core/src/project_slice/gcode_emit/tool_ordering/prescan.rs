//! `GCode.cpp:3611-3647`: by-object prescan ordering of the last instance.

use super::{OrderingScope, ToolOrdering};
use crate::project_slice::gcode_emit::layers::Instance;
use crate::project_slice::island_print_order::OrderedExtrusionLayer;
use crate::project_slice::perimeters::classic::traversal::PreparedPostClassicTraversal;
use crate::project_slice::support_material::InstalledSupportLayer;

pub(in crate::project_slice::gcode_emit) fn last_object_prescan(
    traversal: &PreparedPostClassicTraversal,
    objects: &[Vec<OrderedExtrusionLayer>],
    support: &[Vec<InstalledSupportLayer>],
    instances: &[Vec<Instance>],
) -> Result<ToolOrdering, crate::SliceError> {
    // GCode.cpp:3313-3344,3614-3642 visits model instances, not
    // transformation groups.
    let mut ordered = Vec::new();
    for (object, copies) in instances.iter().enumerate() {
        if !copies.is_empty() {
            let (source, group) = traversal.print_object_config(object);
            ordered.extend(
                group
                    .instance_indices
                    .iter()
                    .map(|&copy| ((source.source_object_index, copy), object)),
            );
        }
    }
    ordered.sort_unstable_by_key(|&(model_order, _)| model_order);
    let (_, last) = ordered.pop().expect("printable instance");
    let build = |object, seed_extruder| {
        super::build(
            traversal,
            objects,
            support,
            OrderingScope::ObjectPrescan {
                object,
                seed_extruder,
            },
        )
    };
    let mut seed = None;
    for (_, object) in ordered {
        seed = build(object, None)?.first_extruder;
        if seed.is_some() {
            break;
        }
    }
    build(last, seed)
}

/// `Print.cpp:3670-3696`: by-object `set_slice_used_filaments` unions every
/// instance's unseeded `ToolOrdering(object, -1)`; first layer separately.
pub(in crate::project_slice::gcode_emit) fn slice_filament_sets(
    traversal: &PreparedPostClassicTraversal,
    objects: &[Vec<OrderedExtrusionLayer>],
    support: &[Vec<InstalledSupportLayer>],
    instances: &[Vec<Instance>],
) -> Result<(Vec<usize>, Vec<usize>), crate::SliceError> {
    let mut first = Vec::new();
    let mut used = Vec::new();
    for (object, copies) in instances.iter().enumerate() {
        if copies.is_empty() {
            continue;
        }
        let ordering = super::build(
            traversal,
            objects,
            support,
            OrderingScope::ObjectPrescan {
                object,
                seed_extruder: None,
            },
        )?;
        if let Some(layer) = ordering.layers.first() {
            first.extend_from_slice(&layer.extruders);
        }
        used.extend_from_slice(ordering.all_extruders());
    }
    first.sort_unstable();
    first.dedup();
    used.sort_unstable();
    used.dedup();
    Ok((used, first))
}
