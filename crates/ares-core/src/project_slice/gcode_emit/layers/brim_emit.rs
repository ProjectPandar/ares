//! Brim emission — the brim prints on object 0's first layer before the
//! object content (`GCode.cpp` emits it ahead of the layer's object
//! entries).

use super::super::{brim, motion, skirt};
use super::entry_builder::EntryBuilder;
use crate::project_slice::perimeters::classic::traversal::PreparedPostClassicTraversal;

#[expect(
    clippy::too_many_arguments,
    reason = "the brim branch shares the chunk loop's emit context"
)]
pub(super) fn emit(
    output: &mut Vec<u8>,
    state: &mut motion::EmitState,
    (brim, skirt, traversal, extruder_id): (
        &[Option<brim::BrimPlan>],
        &Option<skirt::SkirtPlan>,
        &PreparedPostClassicTraversal,
        usize,
    ),
    object_index: usize,
    copy: usize,
    layer_index: usize,
    entry_builder: &mut EntryBuilder<'_>,
    timelapse_context: super::super::timelapse::Context<'_>,
    chunk_perimeter_spacing: f64,
) -> Result<(), crate::SliceError> {
    // GCode.cpp:6019-6061,6648: planar brim is gated only by
    // `first_layer = layer.id() == 0 && abs(bottom_z) < EPSILON`, not by
    // the physical layer position.
    if !state.on_first_layer {
        return Ok(());
    }
    let printer = &traversal.resolved.views.full.printer.remaining;
    let mode = printer.bed_exclude_volume_mode;
    let wait_for_owner_filament = mode != crate::BedExcludeVolumeMode::Shared
        && crate::bed_exclusion::collision_volumes_configured(
            &printer.bed_exclude_volumes.0,
            mode,
            &printer.extruder_bed_exclude_volumes.0,
        );
    let grouped = skirt
        .as_ref()
        .and_then(|plan| plan.group_brims((object_index, copy)));
    // Group assembly (Print.cpp:4297-4389): the component owning this
    // instance emits at its first visiting chunk; emitting marks every
    // instance of the component done (m_objsWithBrim,
    // GCode.cpp:6056-6064,6073-6074).
    let plan = if let Some(component) = grouped.and_then(|components| {
        components
            .iter()
            .find(|component| component.matches((object_index, copy)) && !component.emitted(state))
    }) {
        let plan = component.plan(brim);
        if wait_for_owner_filament && plan.filament_id != extruder_id {
            return Ok(());
        }
        component.mark_done(state);
        plan
    } else {
        if grouped.is_some() {
            return Ok(());
        }
        // No skirt groups own this instance's brim (no skirt plan):
        // the plan emits per copy (Brim.cpp:1004-1010,
        // GCode.cpp:6039-6082) with `ObjectInstanceID` dedup.
        let Some(plan) = brim[object_index].as_ref() else {
            return Ok(());
        };
        if plan.instances.iter().all(|instance| instance.copy != copy) {
            return Ok(());
        }
        if wait_for_owner_filament && plan.filament_id != extruder_id {
            return Ok(());
        }
        if !state.emitted_brim_instances.insert((object_index, copy)) {
            return Ok(());
        }
        plan
    };
    let geometry = entry_builder.geometry(object_index, layer_index, chunk_perimeter_spacing);
    // `GCode.cpp:4496/:4498-4500`: brim emission plans travels against
    // the external boundary; the window closes after the entities and
    // the one-shot disable is armed for the straight travel to the first
    // object point.
    state.use_external_mp = true;
    plan.emit(
        output,
        geometry.view(timelapse_context, object_index, layer_index, false),
        state,
        copy,
    )?;
    state.use_external_mp = false;
    state.avoid_crossing_disabled_once = true;
    Ok(())
}
