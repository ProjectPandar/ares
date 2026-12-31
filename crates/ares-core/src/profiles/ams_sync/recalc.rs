use super::presets::Presets;
use super::{AmsSyncRequest, AmsSyncState, AutoCalculateFlush};

/// `Sidebar::sync_ams_list`'s flushing volume loop (`Plater.cpp:6469-6478`): new slots
/// unconditionally, a changed colour unless disabled, a changed support state only with all;
/// each branch is one arm of the original else-if chain and recalcs only its own slot.
pub(super) fn recalculate_after_sync(
    request: &AmsSyncRequest,
    presets: &Presets<'_>,
    before: &AmsSyncState,
    after: &AmsSyncState,
) -> Vec<usize> {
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
        let recalculated = index >= old_physical
            || (colour_changed && preference != AutoCalculateFlush::Disabled)
            || (support_changed && preference == AutoCalculateFlush::All);
        if recalculated {
            slots.push(index);
        }
    }
    slots
}

fn physical_count(state: &AmsSyncState) -> usize {
    let total = state.slots.filaments.len();
    let mixed = state.filament_is_mixed.as_ref().map_or(0, |flags| {
        flags.iter().take(total).filter(|&&mixed| mixed).count()
    });
    total - mixed
}
