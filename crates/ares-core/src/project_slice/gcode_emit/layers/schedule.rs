//! `GCode.cpp::collect_layers_to_print` object/support pairs and plate chunks.

use super::{object::ObjectLabels, raft_schedule};
use crate::project_slice::{
    belt::brim::BeltBrimPlan, perimeters::classic::traversal::PreparedPostClassicTraversal,
};

mod belt_brim;
mod empty_layers;
mod pairs;

const EPSILON: f64 = 1e-4;

#[derive(Clone, Copy)]
pub(in crate::project_slice::gcode_emit) struct LayerToPrint {
    pub(super) object_index: usize,
    pub(super) object_layer: Option<usize>,
    pub(super) support_layer: Option<usize>,
    // Temporary raft-only adapter; ordinary support owns its raft layers.
    pub(super) raft_layer: Option<usize>,
    pub(super) belt_prologue: Option<usize>,
}

pub(in crate::project_slice::gcode_emit) struct Schedule {
    pub(in crate::project_slice::gcode_emit) warnings: Vec<crate::PrintWarning>,
    pub(in crate::project_slice::gcode_emit) tool_ordering:
        super::super::tool_ordering::ToolOrdering,
    pub(in crate::project_slice::gcode_emit) scoped_orderings:
        Vec<super::super::tool_ordering::ToolOrdering>,
    pub(in crate::project_slice::gcode_emit) merged: Vec<(f64, LayerToPrint)>,
    pub(in crate::project_slice::gcode_emit) raft: Option<raft_schedule::RaftSchedule>,
    pub(super) print_position: Vec<usize>,
    pub(in crate::project_slice::gcode_emit) instances: Vec<Vec<super::instances::Instance>>,
    pub(in crate::project_slice::gcode_emit) tower: Option<super::super::wipe_tower::Data>,
    pub(in crate::project_slice::gcode_emit) label_inventory: super::super::object::LabelInventory,
    pub(super) labels: Vec<Vec<Option<ObjectLabels>>>,
    pub(super) object_layer_counts: Vec<usize>,
    pub(super) layer_count: usize,
    pub(super) skirt_schedule: super::skirt_schedule::SkirtSchedule,
    pub(in crate::project_slice::gcode_emit) belt_brim: Vec<Option<BeltBrimPlan>>,
}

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

    pub(in crate::project_slice::gcode_emit) fn layer_count(&self) -> usize {
        self.layer_count
    }

    /// The sequential by-object `m_layer_count` (`GCode.cpp:3500–3529`).
    pub(in crate::project_slice::gcode_emit) fn m73_layer_count(&self, belt: bool) -> usize {
        if belt {
            // The belt schedule has already removed the empty lead-in.
            return self
                .merged
                .iter()
                .map(|(_, entry)| self.instances[entry.object_index].len())
                .sum();
        }
        self.object_layer_counts
            .iter()
            .zip(&self.instances)
            .map(|(layers, copies)| layers * copies.len())
            .sum()
    }

    /// Per-object layer counts (`GCode.cpp:1721` collection); the
    /// sequential by-object header sums them (`GCode.cpp:3284-3346`).
    pub(in crate::project_slice::gcode_emit) fn object_layer_counts(&self) -> &[usize] {
        &self.object_layer_counts
    }
}

pub(in crate::project_slice::gcode_emit) fn build(
    prepared: &mut crate::project_slice::island_print_order::PreparedPostIslandPrintOrder,
    instances: Vec<Vec<super::instances::Instance>>,
    context: &mut crate::SlicerContext<'_>,
) -> Result<Schedule, crate::SliceError> {
    let objects = &mut prepared.objects;
    let support = &mut prepared.support_layers;
    let original = &mut prepared.predecessor;
    let traversal = &original
        .predecessor
        .predecessor
        .predecessor
        .predecessor
        .predecessor
        .predecessor;
    let object_count = objects.len();
    let settings = &traversal.resolved.views.full;
    let belt_printer = settings.printer.remaining.belt_printer.0;
    let object_options = traversal
        .objects
        .iter()
        .enumerate()
        .map(|(index, source)| {
            let source_index = source
                .predecessor
                .predecessor
                .predecessor
                .predecessor
                .object
                .identity()
                .0;
            let mut options = traversal
                .resolved
                .objects
                .iter()
                .find(|object| object.source_object_index == source_index)
                .expect("print object retains its resolved source")
                .object
                .clone();
            if !support[index].is_empty() {
                options.raft_layers.0 = 0;
            }
            options
        })
        .collect::<Vec<_>>();
    let first_layer_lslices = traversal
        .objects
        .iter()
        .map(|object| object.slices(0))
        .collect::<Vec<_>>();
    let slicing_parameters = traversal
        .objects
        .iter()
        .map(|object| object.slicing_parameters())
        .collect::<Vec<_>>();
    let raft = raft_schedule::build(
        settings,
        &object_options,
        &first_layer_lslices,
        &slicing_parameters,
        traversal.scale,
    )?;
    let belt_brim = if belt_printer {
        let shifts = instances
            .iter()
            .map(|copies| copies[0].shift)
            .collect::<Vec<_>>();
        BeltBrimPlan::generate(traversal, &shifts, support)?
    } else {
        Vec::new()
    };
    let mut tool_ordering = super::super::tool_ordering::build_recommended(
        &mut original
            .predecessor
            .predecessor
            .predecessor
            .predecessor
            .predecessor,
        objects,
        support,
        raft.as_ref(),
        (&belt_brim, &instances),
    )?;
    let belt_purge = tool_ordering.plan_belt_purge(original, objects, support)?;
    let traversal = &original
        .predecessor
        .predecessor
        .predecessor
        .predecessor
        .predecessor
        .predecessor;
    let settings = &traversal.resolved.views.full;
    empty_layers::check_print(traversal, &tool_ordering, belt_purge)?;
    tool_ordering.install_tower_support_layers(support);
    let mut merged = Vec::new();
    let mut raw_zs = Vec::new();
    let mut skirt_layers = Vec::new();
    for (object_index, source) in traversal.objects.iter().enumerate() {
        let mut physical_layers = source.physical_layers();
        if belt_printer {
            // Active purge can retain only a prefix of the prism's layers.
            physical_layers = &physical_layers[..objects[object_index].len()];
        }
        let object_z = physical_layers
            .iter()
            .map(|layer| layer.print_z)
            .collect::<Vec<_>>();
        let support_z = support[object_index]
            .iter()
            .map(|layer| layer.print_z)
            .collect::<Vec<_>>();
        if !belt_printer {
            raw_zs.extend_from_slice(&object_z);
            raw_zs.extend_from_slice(&support_z);
        }
        skirt_layers.extend(
            object_z
                .iter()
                .zip(&objects[object_index])
                .map(|(&z, layer)| {
                    let has_object = layer
                        .islands
                        .iter()
                        .any(|island| !island.entities.is_empty());
                    super::skirt_schedule::Layer::new(z, has_object, has_object)
                }),
        );
        skirt_layers.extend(
            support[object_index]
                .iter()
                .filter_map(super::skirt_schedule::from_support_layer),
        );
        pairs::pair_layers(&mut merged, object_index, &object_z, &support_z);
    }
    if belt_printer {
        belt_brim::schedule(
            (&mut merged, &mut raw_zs),
            (objects, support),
            &belt_brim,
            traversal,
        );
    }
    if let Some(raft) = &raft {
        raw_zs.extend(raft.entries.iter().map(|entry| entry.0));
        skirt_layers.extend(raft.entries.iter().map(|&(z, object, sentinel)| {
            let layer = sentinel - raft_schedule::RAFT_SENTINEL_BASE;
            let has_extrusions = raft.layers[object][layer]
                .islands
                .iter()
                .any(|island| !island.entities.is_empty());
            super::skirt_schedule::Layer::new(z, false, has_extrusions)
        }));
        merged.extend(raft.entries.iter().map(|&(z, object_index, sentinel)| {
            (
                z,
                LayerToPrint {
                    object_index,
                    object_layer: None,
                    support_layer: None,
                    raft_layer: Some(sentinel - raft_schedule::RAFT_SENTINEL_BASE),
                    belt_prologue: None,
                },
            )
        }));
    }
    merged.sort_by(|a, b| a.0.total_cmp(&b.0));
    // Header/tail m_layer_count uses raw unique Z adjacency, not chunk groups.
    raw_zs.sort_by(f64::total_cmp);
    raw_zs.dedup();
    let layer_count = usize::from(!raw_zs.is_empty())
        + raw_zs
            .windows(2)
            .filter(|pair| (pair[1] - pair[0]).abs() >= EPSILON)
            .count();
    let mut empty_first_layers = Vec::new();
    for object_index in (0..object_count).filter(|_| !belt_printer) {
        let first = &merged
            .iter()
            .find(|(_, entry)| entry.object_index == object_index)
            .ok_or_else(|| crate::SliceError::InvalidInput("no layers were detected".into()))?
            .1;
        let object_extrusions = first.object_layer.is_some_and(|layer| {
            objects[object_index][layer]
                .islands
                .iter()
                .any(|island| !island.entities.is_empty())
        });
        let support_extrusions = first
            .support_layer
            .is_some_and(|layer| !support[object_index][layer].support_fills.is_empty());
        let raft_extrusions = first.raft_layer.is_some_and(|layer| {
            raft.as_ref()
                .expect("raft entry retains its adapter")
                .layers[object_index][layer]
                .islands
                .iter()
                .any(|island| !island.entities.is_empty())
        });
        if !object_extrusions && !support_extrusions && !raft_extrusions {
            let (resolved, _) = traversal.print_object_config(object_index);
            let object = &traversal.project.objects()[resolved.source_object_index];
            empty_first_layers.push(object.name().to_owned());
        }
    }
    if !empty_first_layers.is_empty() {
        return Err(empty_layers::first_layer_error(
            traversal,
            empty_first_layers,
        ));
    }
    let warnings = empty_layers::collect(
        &merged,
        traversal,
        (objects, support, &belt_brim, raft.as_ref()),
        &object_options,
        context,
    );
    // Native grouping compares against the group's minimum, not its previous Z.
    let mut begin = 0;
    while begin < merged.len() {
        let minimum = merged[begin].0;
        let mut end = begin + 1;
        while end < merged.len() && merged[end].0 <= minimum + EPSILON {
            end += 1;
        }
        let z = 0.5 * (minimum + merged[end - 1].0);
        for entry in &mut merged[begin..end] {
            entry.0 = z;
        }
        begin = end;
    }
    let print_position = instances
        .iter()
        .map(|copies| {
            copies
                .iter()
                .map(|copy| copy.position)
                .min()
                .expect("print object has printable instances")
        })
        .collect();
    let label_inventory = super::super::object::LabelInventory::new(
        instances.iter().flatten().map(|instance| instance.label_id),
    );
    let labels = (0..object_count)
        .map(|index| {
            (0..instances[index].len())
                .map(|copy| ObjectLabels::from_traversal(traversal, index, copy, &label_inventory))
                .collect()
        })
        .collect();
    let object_layer_counts = objects.iter().map(Vec::len).collect();
    let max_layer_height = super::super::tool_ordering::max_layer_height(
        settings,
        object_options
            .iter()
            .map(|object| object.layer_height.0)
            .fold(0.0, f64::max),
    );
    let skirt_schedule = super::skirt_schedule::SkirtSchedule::new(skirt_layers, max_layer_height);
    let tower = super::super::wipe_tower::prepare(traversal, original, support, &mut tool_ordering)
        .map(|planned| {
            planned.generate(
                settings,
                traversal.scale,
                (
                    tool_ordering.all_extruders(),
                    tool_ordering
                        .layers
                        .last()
                        .expect("active tower retains its last layer"),
                ),
                (
                    // Print.cpp owns final purge height in Print::objects().front().
                    super::super::tool_ordering::object_options(traversal, 0)
                        .layer_height
                        .0,
                    super::super::wipe_tower::plate_position(traversal).map(|axis| axis as f32),
                ),
            )
        })
        .transpose()
        .map_err(|error| {
            crate::SliceError::InvalidInput(format!("wipe tower geometry: {error:?}"))
        })?;
    if let Some(tower) = &tower {
        tower.validate_printable_bottom(traversal)?;
        tower.validate_compacted_clearance(traversal)?;
    }
    tool_ordering.assign_custom_gcodes(traversal);
    // The prepared tower moves into emission state before the by-object layer pass.
    let scoped_orderings =
        if settings.process.print.print_sequence == crate::ProcessPrintSequence::ByObject {
            super::super::tool_ordering::build_sequential(
                traversal,
                objects,
                support,
                (raft.as_ref(), &belt_brim),
            )?
        } else {
            Vec::new()
        };
    Ok(Schedule {
        warnings,
        tower,
        tool_ordering,
        scoped_orderings,
        merged,
        raft,
        print_position,
        instances,
        label_inventory,
        labels,
        object_layer_counts,
        layer_count,
        skirt_schedule,
        belt_brim,
    })
}
