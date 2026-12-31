//! `GCode.cpp::collect_layers_to_print` object/support pairs and plate chunks.

use super::object::ObjectLabels;
use crate::project_slice::belt::brim::BeltBrimPlan;
use crate::project_slice::gcode_emit::tool_ordering::ExportOrdering;

mod belt_brim;
mod brim;
mod empty_layers;
mod object_counts;
mod pairs;

const EPSILON: f64 = 1e-4;

#[derive(Clone, Copy)]
pub(in crate::project_slice::gcode_emit) struct LayerToPrint {
    pub(super) object_index: usize,
    pub(super) object_layer: Option<usize>,
    pub(super) support_layer: Option<usize>,
    pub(super) belt_prologue: Option<usize>,
}

pub(in crate::project_slice::gcode_emit) struct Schedule {
    pub(in crate::project_slice::gcode_emit) warnings: Vec<crate::PrintWarning>,
    pub(in crate::project_slice::gcode_emit) tool_ordering:
        super::super::tool_ordering::ToolOrdering,
    pub(in crate::project_slice::gcode_emit) scoped_orderings:
        Vec<super::super::tool_ordering::ToolOrdering>,
    pub(in crate::project_slice::gcode_emit) export_ordering: ExportOrdering,
    pub(in crate::project_slice::gcode_emit) startup_orderings:
        Vec<super::super::tool_ordering::CopyPlan>,
    pub(in crate::project_slice::gcode_emit) copy_orderings:
        Vec<super::super::tool_ordering::CopyOrdering>,
    pub(in crate::project_slice::gcode_emit) process_orderings:
        Vec<super::super::tool_ordering::CopyOrdering>,
    /// `GCode.cpp:3650,4639`: objects print one after the other, unless the ordering in
    /// scope prints the planned tower.
    pub(in crate::project_slice::gcode_emit) by_object: bool,
    pub(in crate::project_slice::gcode_emit) slice_used_filaments: Vec<usize>,
    pub(in crate::project_slice::gcode_emit) merged: Vec<(f64, LayerToPrint)>,
    pub(super) print_position: Vec<usize>,
    pub(in crate::project_slice::gcode_emit) instances: Vec<Vec<super::instances::Instance>>,
    pub(in crate::project_slice::gcode_emit) tower: Option<super::super::wipe_tower::Data>,
    pub(in crate::project_slice::gcode_emit) label_inventory: super::super::object::LabelInventory,
    pub(super) labels: Vec<Vec<Option<ObjectLabels>>>,
    pub(super) object_layer_counts: Vec<usize>,
    pub(super) sequential_layer_counts: Vec<usize>,
    pub(super) layer_count: usize,
    pub(super) skirt_schedule: super::skirt_schedule::SkirtSchedule,
    pub(in crate::project_slice::gcode_emit) belt_brim: Vec<Option<BeltBrimPlan>>,
}

impl Schedule {
    pub(in crate::project_slice::gcode_emit) fn layer_count(&self) -> usize {
        self.layer_count
    }

    /// Per-object layer counts (`GCode.cpp:1721` collection); the
    /// sequential by-object header sums them (`GCode.cpp:3284-3346`).
    pub(in crate::project_slice::gcode_emit) fn object_layer_counts(&self) -> &[usize] {
        &self.object_layer_counts
    }

    pub(in crate::project_slice::gcode_emit) fn export_ordering(
        &self,
    ) -> &super::super::tool_ordering::ToolOrdering {
        self.export_ordering
            .resolve(&self.tool_ordering, &self.scoped_orderings)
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
    let belt_brim = if belt_printer {
        let shifts = instances
            .iter()
            .map(|copies| copies[0].shift)
            .collect::<Vec<_>>();
        BeltBrimPlan::generate(traversal, &shifts, support)?
    } else {
        Vec::new()
    };
    let (mut tool_ordering, scoped_orderings, needs_sequential_listing) =
        super::super::tool_ordering::build_recommended(
            &mut original
                .predecessor
                .predecessor
                .predecessor
                .predecessor
                .predecessor,
            objects,
            support,
            (&belt_brim, &instances),
        )?;
    tool_ordering.nozzle_group_failed = tool_ordering
        .saved_diagnostics
        .iter()
        .any(|event| matches!(event, crate::SavedProjectDiagnostic::NozzleGroupBuildFailed));
    if tool_ordering.nozzle_group_failed
        && let Some(callback) = context.saved_project_diagnostic_callback()
    {
        callback(crate::SavedProjectDiagnostic::NozzleGroupBuildFailed);
        tool_ordering.saved_diagnostics.retain(|event| {
            !matches!(event, crate::SavedProjectDiagnostic::NozzleGroupBuildFailed)
        });
    }
    let belt_purge = tool_ordering.plan_belt_purge(original, objects, support)?;
    let traversal = &original
        .predecessor
        .predecessor
        .predecessor
        .predecessor
        .predecessor
        .predecessor;
    let settings = &traversal.resolved.views.full;
    let object_options = (0..object_count)
        .map(|index| super::super::tool_ordering::object_options(traversal, index))
        .collect::<Vec<_>>();
    empty_layers::check_print(traversal, &tool_ordering, belt_purge)?;
    if tool_ordering.tower_type.is_some() {
        crate::print::validate::validate_tower_layering_deferred(
            &traversal.project,
            &traversal.resolved,
        )?;
    }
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
    merged.sort_by(|a, b| a.0.total_cmp(&b.0));
    empty_layers::check_first_layers(&merged, traversal, objects, support)?;
    let sequential_layer_counts = object_counts::count(object_counts::Input {
        traversal,
        objects,
        support,
        belt_brim: &belt_brim,
        belt: belt_printer,
    });
    // Header/tail m_layer_count uses raw unique Z adjacency, not chunk groups.
    raw_zs.sort_by(f64::total_cmp);
    raw_zs.dedup();
    let layer_count = usize::from(!raw_zs.is_empty())
        + raw_zs
            .windows(2)
            .filter(|pair| (pair[1] - pair[0]).abs() >= EPSILON)
            .count();
    let warnings = empty_layers::collect(
        &merged,
        traversal,
        (objects, support, &belt_brim),
        &object_options,
        context,
    );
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
        super::super::tags::Tags::of(traversal).is_bbl()
            && super::super::header::enabled(traversal),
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
    let sequential = settings.process.print.print_sequence == crate::ProcessPrintSequence::ByObject;
    let scoped_orderings = if needs_sequential_listing {
        super::super::tool_ordering::process_sequential_grouping(
            &mut original
                .predecessor
                .predecessor
                .predecessor
                .predecessor
                .predecessor,
            objects,
            support,
            (&belt_brim, &instances),
            &mut tool_ordering,
        )?
    } else {
        scoped_orderings
    };
    let traversal = &original
        .predecessor
        .predecessor
        .predecessor
        .predecessor
        .predecessor
        .predecessor;
    let cached = !scoped_orderings.is_empty();
    let scoped_orderings = if sequential && !cached {
        super::super::tool_ordering::build_sequential(
            traversal,
            objects,
            support,
            (&belt_brim, &instances),
        )?
    } else {
        scoped_orderings
    };
    let export_ordering = if sequential {
        ExportOrdering::sequential(traversal, objects, support, (&instances, cached))?
    } else {
        ExportOrdering::Print
    };
    let by_object = sequential
        && (tower.is_none()
            || export_ordering
                .resolve(&tool_ordering, &scoped_orderings)
                .tower_type
                .is_none());
    let startup_orderings = if sequential {
        super::super::tool_ordering::build_startup_orderings(
            traversal,
            objects,
            support,
            (&belt_brim, &instances),
            (cached, &scoped_orderings),
        )?
    } else {
        Vec::new()
    };
    let copy_orderings = if by_object {
        super::super::tool_ordering::build_copy_orderings(
            traversal,
            objects,
            support,
            (&belt_brim, &instances),
            (cached, &scoped_orderings),
        )?
    } else {
        Vec::new()
    };
    let process_orderings = if sequential {
        super::super::tool_ordering::build_process_orderings(
            traversal,
            objects,
            support,
            (&belt_brim, &instances),
            (cached, &scoped_orderings),
        )?
    } else {
        Vec::new()
    };
    // Native grouping compares against the group's minimum, not its previous Z.
    // Sequential by-object printing (`GCode.cpp:4715`) collects each print
    // object's layers separately, so neighbouring copies keep their own Z.
    if !by_object {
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
    }
    tool_ordering.assign_custom_gcodes(traversal);
    let (slice_used_filaments, slice_first_layer_filaments) = if sequential {
        super::super::tool_ordering::slice_filament_sets(traversal, objects, support, &instances)?
    } else {
        (
            tool_ordering.all_extruders().to_vec(),
            tool_ordering
                .layers
                .first()
                .map(|layer| layer.extruders.clone())
                .unwrap_or_default(),
        )
    };
    let resolved = &mut original
        .predecessor
        .predecessor
        .predecessor
        .predecessor
        .predecessor
        .predecessor
        .resolved;
    resolved.slice_used_filaments = slice_used_filaments.clone();
    resolved.slice_first_layer_filaments = slice_first_layer_filaments.clone();
    Ok(Schedule {
        warnings,
        tower,
        tool_ordering,
        scoped_orderings,
        export_ordering,
        startup_orderings,
        copy_orderings,
        process_orderings,
        by_object,
        slice_used_filaments,
        merged,
        print_position,
        instances,
        label_inventory,
        labels,
        object_layer_counts,
        sequential_layer_counts,
        layer_count,
        skirt_schedule,
        belt_brim,
    })
}
