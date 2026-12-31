use super::presets::Presets;
use super::{AmsSyncRequest, AmsSyncState, AutoCalculateFlush};
use crate::options::flush_matrix::initialize_slot;
use crate::profiles::catalog::Catalog;
use crate::{ProfileSelection, SliceError};

/// `Sidebar::sync_ams_list`'s flushing volume loop (`Plater.cpp:6469-6478`): new slots
/// unconditionally, a changed colour unless disabled, a changed support state only with all;
/// each branch is one arm of the original else-if chain and recalcs only its own slot.
pub(super) fn recalculate_after_sync(
    catalog: &Catalog,
    request: &AmsSyncRequest,
    presets: &Presets<'_>,
    before: &AmsSyncState,
    after: &mut AmsSyncState,
) -> Result<(), SliceError> {
    let old_physical = physical_count(before);
    let new_physical = physical_count(after);
    let preference = request.auto_calculate_flush;
    let mut slots = Vec::new();
    for index in 0..new_physical {
        let colour_changed =
            before.slots.filament_colour.get(index) != after.slots.filament_colour.get(index);
        let support_changed = presets
            .is_support(before.slots.filaments.get(index).map_or("", String::as_str))
            != presets.is_support(after.slots.filaments.get(index).map_or("", String::as_str));
        let recalculated = if index >= old_physical {
            true
        } else if colour_changed && preference != AutoCalculateFlush::Disabled {
            true
        } else {
            support_changed && preference == AutoCalculateFlush::All
        };
        if recalculated {
            slots.push(index);
        }
    }
    if slots.is_empty() {
        return Ok(());
    }
    let selection = ProfileSelection::new(
        request.process.clone(),
        request.printer.clone(),
        after.slots.filaments.clone(),
    )?;
    let composed = catalog.compose(&selection)?;
    let mut settings = composed.profile.settings().clone();
    settings.filament.gcode.filament_colour.0 = after.slots.filament_colour.clone();
    settings.project.preset.filament_multi_colour.0 = after.slots.filament_multi_colour.clone();
    settings.project.preset.filament_colour_type.0 = after.slots.filament_colour_type.clone();
    settings.project.print.flush_volumes_matrix.0 = after.slots.flush_volumes_matrix.clone();
    let mixed: Vec<bool> = (0..after.slots.filaments.len())
        .map(|index| {
            after
                .filament_is_mixed
                .as_ref()
                .and_then(|flags| flags.get(index))
                .copied()
                .unwrap_or(false)
        })
        .collect();
    for slot in slots {
        initialize_slot(&mut settings, &composed.raw, slot, &mixed);
    }
    after.slots.flush_volumes_matrix = settings.project.print.flush_volumes_matrix.0.clone();
    Ok(())
}

fn physical_count(state: &AmsSyncState) -> usize {
    let total = state.slots.filaments.len();
    let mixed = state.filament_is_mixed.as_ref().map_or(0, |flags| {
        flags.iter().take(total).filter(|&&mixed| mixed).count()
    });
    total - mixed
}
