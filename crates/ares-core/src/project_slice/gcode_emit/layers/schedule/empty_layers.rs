//! `GCode.cpp:2386–2467`: empty first layers and gaps between extrusions.
use super::{LayerToPrint, raft_schedule};
use crate::project_slice::{
    belt::brim::BeltBrimPlan,
    gcode_emit::{empty_print_error, tool_ordering::ToolOrdering},
    island_print_order::OrderedExtrusionLayer,
    perimeters::classic::traversal::PreparedPostClassicTraversal,
    support_material::InstalledSupportLayer,
};
use crate::{ObjectOptions, PrintWarning, SlicerContext, SlicingNotificationType, WarningLevel};

type LayerExtrusions<'a> = (
    &'a [Vec<OrderedExtrusionLayer>],
    &'a [Vec<InstalledSupportLayer>],
    &'a [Option<BeltBrimPlan>],
    Option<&'a raft_schedule::RaftSchedule>,
);

// Print.cpp:3614–3625 checks ordinary print-wide tools before collecting object errors.
pub(super) fn check_print(
    traversal: &PreparedPostClassicTraversal,
    ordering: &ToolOrdering,
    belt_purge: bool,
) -> Result<(), crate::SliceError> {
    let settings = &traversal.resolved.views.full;
    if !belt_purge
        && settings.process.print.print_sequence != crate::ProcessPrintSequence::ByObject
        && ordering.last_extruder().is_none()
        && !crate::project::effective_config::usage::has_wipe_tower(
            settings,
            settings.filament.gcode.filament_diameter.0.len(),
        )
    {
        return Err(empty_print_error(traversal));
    }
    Ok(())
}

/// `GCode.cpp:2386-2401`: reject an object whose first collected layer has
/// no extrusions, before layer counts, warnings or emission consume it.
pub(super) fn check_first_layers(
    merged: &[(f64, LayerToPrint)],
    traversal: &PreparedPostClassicTraversal,
    objects: &[Vec<OrderedExtrusionLayer>],
    support: &[Vec<InstalledSupportLayer>],
    raft: Option<&raft_schedule::RaftSchedule>,
) -> Result<(), crate::SliceError> {
    let belt_printer = traversal
        .resolved
        .views
        .full
        .printer
        .remaining
        .belt_printer
        .0;
    let mut empty_first_layers = Vec::new();
    for object_index in (0..objects.len()).filter(|_| !belt_printer) {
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
            raft.expect("raft entry retains its adapter").layers[object_index][layer]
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
    if empty_first_layers.is_empty() {
        Ok(())
    } else {
        Err(first_layer_error(traversal, empty_first_layers))
    }
}

pub(super) fn first_layer_error(
    traversal: &PreparedPostClassicTraversal,
    object_names: Vec<String>,
) -> crate::SliceError {
    let process = &traversal.resolved.views.full.process;
    crate::SliceError::EmptyFirstLayers {
        object_names,
        plate_index: traversal.project.first_plate_id(),
        layer_height: f64::from(process.object.layer_height.0 as f32),
        wall_loops: process.region.wall_loops.0,
        sparse_infill_density: f64::from(process.region.sparse_infill_density.0 as f32),
    }
}

pub(super) fn collect(
    merged: &[(f64, LayerToPrint)],
    traversal: &PreparedPostClassicTraversal,
    (objects, support, brim, raft): LayerExtrusions<'_>,
    options: &[ObjectOptions],
    context: &mut SlicerContext<'_>,
) -> Vec<PrintWarning> {
    let printer = &traversal.resolved.views.full.printer.remaining;
    let belt_printer = printer.belt_printer.0;
    let mut last: Vec<Option<(f64, bool)>> = vec![None; objects.len()];
    let mut ranges = vec![Vec::new(); objects.len()];
    for &(z, entry) in merged {
        let object = entry.object_index;
        let has_object = entry.object_layer.is_some_and(|layer| {
            objects[object][layer]
                .islands
                .iter()
                .any(|island| !island.entities.is_empty())
        });
        let has_support = entry
            .support_layer
            .is_some_and(|layer| !support[object][layer].support_fills.is_empty());
        let has_raft = entry.raft_layer.is_some_and(|layer| {
            raft.expect("raft entry retains its adapter").layers[object][layer]
                .islands
                .iter()
                .any(|island| !island.entities.is_empty())
        });
        let support_present = entry.support_layer.is_some() || entry.raft_layer.is_some();
        let has_extrusions = has_object || has_support || has_raft || entry.belt_prologue.is_some();
        if !has_extrusions && !support_present {
            continue;
        }
        let config = &options[object];
        let top = config.support_top_z_distance.0;
        let bottom = if config.support_bottom_z_distance.0 == 0.0 {
            top
        } else {
            config.support_bottom_z_distance.0
        };
        let top = (top / config.layer_height.0).ceil() * config.layer_height.0;
        let bottom = (bottom / config.layer_height.0).ceil() * config.layer_height.0;
        let height = if let Some(layer) = entry.object_layer {
            traversal.objects[object].physical_layers()[layer].height
        } else if let Some(layer) = entry.support_layer {
            support[object][layer].height
        } else if let Some(index) = entry.belt_prologue {
            brim[object]
                .as_ref()
                .expect("prologue entry retains its brim plan")
                .prologue[index]
                .height
        } else {
            raft.expect("raft entry retains its adapter").plans[object][entry
                .raft_layer
                .expect("non-object/non-support entry is raft")]
            .z
            .height
        };
        let mut extra_gap = if support_present { bottom } else { top };
        if last[object].is_some_and(|(_, is_support)| is_support) {
            extra_gap = extra_gap.max(config.raft_contact_distance.0);
        }
        let previous_z = last[object].map_or(0.0, |(z, _)| z);
        let maximal_print_z = previous_z + height + extra_gap.max(0.0);
        let belt_leading_gap = belt_printer && last[object].is_none();
        if (has_object || support_present)
            && has_extrusions
            && !belt_leading_gap
            && z > maximal_print_z + 2.0 * super::EPSILON
        {
            ranges[object].push((previous_z, z));
        }
        if has_extrusions {
            last[object] = Some((z, support_present));
        }
    }
    let mut warnings = Vec::new();
    for (object, ranges) in ranges.into_iter().enumerate() {
        if ranges.is_empty() {
            continue;
        }
        let mut message = String::new();
        for (from, to) in ranges.into_iter().take(5) {
            use std::fmt::Write;
            let from = super::super::super::motion::format::ostream(from);
            let to = super::super::super::motion::format::ostream(to);
            writeln!(
                message,
                "The object has empty layers between {from} and {to} and can’t be printed."
            )
            .expect("writing to String");
        }
        let (resolved, _) = traversal.print_object_config(object);
        let name = traversal.project.objects()[resolved.source_object_index].name();
        message.push_str(&format!("Object: {name}\nParts of the object at these heights may be too thin or the object may have a faulty mesh."));
        let warning = PrintWarning {
            level: WarningLevel::Critical,
            message_type: SlicingNotificationType::EmptyGcodeLayers,
            message,
            link: None,
        };
        // PrintBase.hpp:305–330 sends another print-step status only if this warning changed.
        if warnings.last() != Some(&warning) {
            context.report_print_warning(&warning);
        }
        warnings.push(warning);
    }
    warnings
}
