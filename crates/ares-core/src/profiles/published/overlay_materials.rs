//! `PresetBundle.cpp:6940-8037`: published material entries, type gate,
//! full detach, colour, slot growth/capacity and mixed definitions.

mod full;
mod partial;
mod state;

use std::collections::BTreeMap;

use crate::PublishedConfig;
use crate::profiles::PresetSelection;
use crate::profiles::project_selection::PresetRecord;

use super::ConfigMap;
use super::overlay_growth::is_mixed_slot;
use super::overlay_place::place_materials;
use super::overlay_slot::finalize_placeholder;
use state::MaterialState;

pub(super) struct MaterialInput<'a> {
    pub selection: &'a PresetSelection,
    pub receiver_printer: &'a ConfigMap,
    pub published: &'a PublishedConfig,
    pub slots: &'a mut Vec<String>,
    pub filaments: &'a mut Vec<ConfigMap>,
    pub project: &'a mut ConfigMap,
    pub skipped: &'a mut Vec<String>,
    pub replacements: &'a mut Vec<String>,
    pub relocations: &'a mut BTreeMap<usize, usize>,
}

pub(super) fn apply_materials(input: MaterialInput<'_>) {
    let MaterialInput {
        selection,
        receiver_printer,
        published,
        slots,
        filaments,
        project,
        skipped,
        replacements,
        relocations,
    } = input;
    let Some(placement) = place_materials(super::overlay_place::PlacementInput {
        selection,
        receiver_printer,
        published,
        slots: &mut *slots,
        filaments: &mut *filaments,
        project: &mut *project,
        skipped: &mut *skipped,
        replacements: &mut *replacements,
        relocations: &mut *relocations,
    }) else {
        return;
    };
    let super::overlay_place::Placement {
        payload,
        entries,
        records,
        physical_capacity,
        mixed_final,
        placeholders,
        virtual_gaps,
    } = placement;
    let mut extra_records: Vec<PresetRecord> = Vec::new();
    let mut full_dedup: BTreeMap<String, (String, ConfigMap)> = BTreeMap::new();
    let mut mixed_final = mixed_final;
    let mut state = MaterialState {
        payload: &payload,
        slots,
        filaments,
        project,
        records: &records,
        extra_records: &mut extra_records,
        full_dedup: &mut full_dedup,
        skipped,
        replacements,
        mixed_final: &mut mixed_final,
        placeholders: placeholders.clone(),
    };
    for entry in &entries {
        partial::apply_entry(entry, &mut state);
    }
    for gap in virtual_gaps {
        if !is_mixed_slot(state.project, gap) {
            finalize_placeholder(state.project, gap, state.mixed_final);
            state.replacements.push(format!(
                "slot {gap}: unassigned mixed filament (the printer's filament limit is {physical_capacity})"
            ));
        }
    }
}
