//! `Print.cpp:3670–3800`: per-object dynamic planning and stitched publication.

use std::collections::{BTreeMap, BTreeSet};

use super::super::super::layered_group::{LayeredNozzleGroupResult, normalize_map_per_layer};
use super::super::super::{LayerTools, OrderingScope, ToolOrdering, collect_layers, finish_layers};
use super::{DynamicOrder, Input, context::Context, dynamic};
use crate::project_slice::belt::brim::BeltBrimPlan;
use crate::project_slice::gcode_emit::layers::{Instance, RaftSchedule};
use crate::project_slice::gcode_emit::wipe_tower_estimate::config::DynamicPrintConfig;
use crate::project_slice::island_print_order::OrderedExtrusionLayer;
use crate::project_slice::perimeters::classic::traversal::PreparedPostClassicTraversal;
use crate::project_slice::support_material::InstalledSupportLayer;
use crate::{ProjectSettings, SliceError};

pub(in crate::project_slice::gcode_emit) struct Planned {
    pub(in crate::project_slice::gcode_emit) order: DynamicOrder,
    pub(in crate::project_slice::gcode_emit) scoped_orderings: Vec<ToolOrdering>,
}

pub(in crate::project_slice::gcode_emit) fn plan(
    traversal: &PreparedPostClassicTraversal,
    objects: &[Vec<OrderedExtrusionLayer>],
    support: &[Vec<InstalledSupportLayer>],
    (raft, brims, instances): (
        Option<&RaftSchedule>,
        &[Option<BeltBrimPlan>],
        &[Vec<Instance>],
    ),
    (input, checkpoint, geometry, config, used_filaments): (
        Input<'_>,
        &ProjectSettings,
        Vec<BTreeSet<usize>>,
        DynamicPrintConfig,
        &[usize],
    ),
) -> Result<Planned, SliceError> {
    let input = &input;
    let object_count = objects.len();
    let mut scoped = (0..object_count).map(|_| None).collect::<Vec<_>>();
    let mut status = dynamic::NozzleStatusRecorder::new();
    let mut seed_extruder = None;
    let mut layer_maps = Vec::new();
    let mut stitched_filaments = Vec::new();
    let mut single_order = None;
    for object in model_order(traversal, instances, object_count) {
        let seeded = seed_extruder.is_some();
        let collected = collect_layers(
            traversal,
            objects,
            support,
            (raft, brims),
            OrderingScope::Object {
                object,
                seed_extruder,
            },
        )?;
        let context = Context::build_filament_group_context(
            input,
            checkpoint,
            &collected.layers,
            geometry.clone(),
            (config.clone(), status.nozzle_filament_map().clone()),
        )?;
        let (order, next_status) = dynamic::plan(
            &context,
            (input, checkpoint, &config),
            (&collected.layers, &geometry),
            seeded,
            &status,
        )?;
        status = next_status;
        let mut finished =
            finish_layers(traversal, collected, (true, seeded), Some(&order.sequences))?;
        if let Some(last) = finished.last_extruder() {
            seed_extruder = Some(last);
        }
        // Print.cpp:3745-3775 caches each object's ordering with its own plan.
        finished.layered_group = Some(order.layered.clone());
        if object_count == 1 {
            single_order = Some(order);
        } else {
            layer_maps.extend(order.layered.layer_maps().iter().cloned());
            stitched_filaments.extend(finished.layers.iter().map(|layer| layer.extruders.clone()));
        }
        scoped[object] = Some(finished);
    }
    let scoped_orderings = scoped
        .into_iter()
        .map(|ordering| ordering.expect("every print object is planned"))
        .collect::<Vec<_>>();
    let order = if let Some(order) = single_order {
        order
    } else {
        let stitched_layers = stitched_filaments
            .iter()
            .map(|extruders| LayerTools {
                extruders: extruders.clone(),
                ..LayerTools::default()
            })
            .collect::<Vec<_>>();
        let stitched_context = Context::build_filament_group_context(
            input,
            checkpoint,
            &stitched_layers,
            geometry,
            (config, BTreeMap::new()),
        )?;
        normalize_map_per_layer(&mut layer_maps, &stitched_filaments);
        let layered = LayeredNozzleGroupResult::layered(
            layer_maps,
            &stitched_context.nozzle_groups,
            used_filaments,
            stitched_filaments.clone(),
        )
        .unwrap_or_default();
        DynamicOrder {
            sequences: stitched_filaments,
            layered,
        }
    };
    Ok(Planned {
        order,
        scoped_orderings,
    })
}

fn model_order(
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
