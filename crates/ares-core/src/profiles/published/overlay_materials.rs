//! `PresetBundle.cpp:6940-8082`: published material entries, type gate,
//! full detach, colour, slot growth/capacity and mixed definitions.

mod entry;
mod full;
pub(super) mod state;

use std::collections::BTreeMap;

use crate::PublishedConfig;
use crate::SliceError;
use crate::profiles::{PresetCatalogHandle, PresetSelection};

use super::catalog::candidates;
use super::{ConfigMap, strings};
use entry::apply_entries;
use state::{MaterialState, MaterialStateInit};

pub(super) struct MaterialInput<'a> {
    pub catalog: &'a PresetCatalogHandle,
    pub installed_filaments: &'a [String],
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

pub(super) fn apply_materials(input: MaterialInput<'_>) -> Result<(), SliceError> {
    let MaterialInput {
        catalog,
        installed_filaments,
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
    let project_map = project.clone();
    let slot_names = strings(&project_map, "filament_settings_id");
    *slots = slot_names.clone();
    let input_filaments = filaments.clone();
    let resolved_candidates = candidates(catalog, selection, installed_filaments)?;
    let mut state = MaterialState::new(MaterialStateInit {
        selection,
        catalog_source: catalog,
        receiver_printer,
        published,
        slots: slot_names,
        filaments: &input_filaments,
        project: project_map,
        catalog: resolved_candidates,
        skipped: std::mem::take(skipped),
        replacements: std::mem::take(replacements),
        relocations: std::mem::take(relocations),
    });
    super::overlay_place::place_materials(&mut state, receiver_printer)?;
    apply_entries(&mut state)?;
    let (out_slots, out_filaments) = state.finish();
    *slots = out_slots;
    *filaments = out_filaments;
    *project = state.project;
    *skipped = state.skipped;
    *replacements = state.replacements;
    *relocations = state.relocations;
    Ok(())
}
