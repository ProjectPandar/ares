//! `PrintApply.cpp:129–167`, `ShortestPath.cpp:2015–2036`: printable instances.

use crate::project_slice::{
    belt::planner_active, perimeters::classic::traversal::PreparedPostClassicTraversal,
};

#[derive(Clone, Copy)]
pub(in crate::project_slice::gcode_emit) struct Instance {
    pub(super) copy: usize,
    pub(in crate::project_slice::gcode_emit) source_instance: usize,
    pub(in crate::project_slice::gcode_emit) label_id: u32,
    pub(in crate::project_slice::gcode_emit) shift: crate::geometry::Point,
    pub(super) position: usize,
    pub(super) arrange_order: usize,
}

pub(in crate::project_slice::gcode_emit) fn collect(
    traversal: &PreparedPostClassicTraversal,
) -> Vec<Vec<Instance>> {
    let mut instances = Vec::with_capacity(traversal.objects.len());
    let mut owners = Vec::new();
    let mut centers = Vec::new();
    let mut model_indices = Vec::new();
    let mut source_instances = Vec::new();
    for (object_index, prepared) in traversal.objects.iter().enumerate() {
        let (source_index, transform_index) = prepared
            .predecessor
            .predecessor
            .predecessor
            .predecessor
            .object
            .identity();
        let resolved = traversal
            .resolved
            .objects
            .iter()
            .find(|object| object.source_object_index == source_index)
            .expect("print object retains resolved instance membership");
        let object = &traversal.project.objects()[source_index];
        let center = crate::project_slice::centering::center(
            object,
            &resolved.print_objects[transform_index],
            traversal.scale,
        )
        .expect("sliced object retains its raw center");
        let copies = resolved.print_objects[transform_index]
            .instance_indices
            .iter()
            .enumerate()
            .map(|(copy, &source_instance)| {
                let shift = super::super::footprint::instance_shift(
                    &object.instances()[source_instance],
                    center,
                    traversal.scale,
                );
                owners.push((object_index, copy));
                model_indices.push(source_index);
                source_instances.push(source_instance);
                centers.push((shift.x(), shift.y()));
                Instance {
                    copy,
                    source_instance,
                    label_id: object.instances()[source_instance].labeled_id(),
                    shift,
                    position: 0,
                    arrange_order: 0,
                }
            })
            .collect::<Vec<_>>();
        instances.push(copies);
    }
    let purge_source = planner_active(&traversal.resolved)
        .then(|| {
            traversal
                .resolved
                .objects
                .iter()
                .find(|object| object.object.belt_purge_tower_object.0)
                .map(|object| object.source_object_index)
        })
        .flatten();
    // Print.cpp:934 initializes by model-object index, not split PrintObject index.
    if in_model_order(traversal) {
        for (rank, index) in super::object_order::model_order_with_purge(
            &model_indices,
            &source_instances,
            purge_source,
        )
        .into_iter()
        .enumerate()
        {
            let (object, copy) = owners[index];
            instances[object][copy].arrange_order = rank + 1;
        }
    }
    // Bucket identity remains independent of the model-order field.
    let print = &traversal.resolved.views.full.process.print;
    let mut order = if print.print_sequence == crate::ProcessPrintSequence::ByLayer {
        match print.print_order {
            crate::ProcessPrintOrder::Default => {
                super::object_order::reference_order(&centers, traversal.scale)
            }
            crate::ProcessPrintOrder::Snake => super::object_order::snake_order(&centers),
            crate::ProcessPrintOrder::BestOfStrategies => {
                super::object_order::best_of_order(&centers, traversal.scale)
            }
            crate::ProcessPrintOrder::AsObjectList => {
                let mut order =
                    super::object_order::chain_instance_order(&centers, seed(traversal));
                order.reverse();
                order
            }
        }
    } else {
        let mut order = super::object_order::chain_instance_order(&centers, seed(traversal));
        order.reverse();
        order
    };
    if let Some(purge_source) = purge_source {
        order.sort_by_key(|&index| model_indices[index] != purge_source);
    }
    for (position, index) in order.into_iter().enumerate() {
        let (object, copy) = owners[index];
        instances[object][copy].position = position;
    }
    instances
}

/// `GCode.cpp:2791-2796`: `print_order == PrintOrder::AsObjectList` selects the
/// model order instead of the nearest-neighbour chain.
pub(super) fn as_object_list(traversal: &PreparedPostClassicTraversal) -> bool {
    let print = &traversal.resolved.views.full.process.print;
    print.print_sequence == crate::ProcessPrintSequence::ByLayer
        && print.print_order == crate::ProcessPrintOrder::AsObjectList
}

fn seed(traversal: &PreparedPostClassicTraversal) -> (i64, i64) {
    // GCode.cpp:7270 (v2.5.0-beta) constructs Point directly, not Point::new_scale.
    let [x, y] = super::super::wipe_tower::plate_position(traversal);
    (x as i64, y as i64)
}

/// `GCode.cpp:3616,3680-3692`: these prints visit whole instances in the order of the
/// model's objects and instances.
pub(super) fn in_model_order(traversal: &PreparedPostClassicTraversal) -> bool {
    let print = &traversal.resolved.views.full.process.print;
    print.print_sequence == crate::ProcessPrintSequence::ByObject
        || print.print_order == crate::ProcessPrintOrder::AsObjectList
}
