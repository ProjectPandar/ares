//! The plater's config for an explicit selection: `PresetBundle::full_fff_config` over the
//! selected presets (PresetBundle.cpp:5536-5841), with the volume types `load_selections` puts in
//! the project config (4196-4216).

use super::{
    LoadedCatalog, PresetCollectionState, PresetConfig, PresetOutcome, PresetRecord,
    collection::Collection,
    groups::{self, FullFffGroups, Selected},
    preset_editor::{draft, spec},
};
use crate::PresetEdit;
use crate::{
    ProfileKind, ProfileSelection, SliceError, profiles::catalog::ComposedSelection,
    project::raw_settings::RawConfigValue,
};

/// The selected presets composed as full_fff_config. Both upstream routes load the same resolved
/// presets, so the catalog composes their values; full_fff_config decides the keys below and the
/// returned groups, which replace the loaded config's.
pub(in crate::profiles) fn compose(
    catalog: &LoadedCatalog,
    selection: &ProfileSelection,
    edits: &[crate::PresetEdit],
) -> Result<(ComposedSelection, FullFffGroups), SliceError> {
    let mut composed = catalog.catalog.compose_with_edits(selection, edits)?;
    let processes = catalog.collection(ProfileKind::Process)?;
    let printers = catalog.collection(ProfileKind::Machine)?;
    let filaments = catalog.collection(ProfileKind::Filament)?;
    let process_record = record(processes, composed.profile.process_name())?;
    let printer_record = record(printers, composed.profile.machine_name())?;
    let slot_records = composed
        .profile
        .filament_names()
        .iter()
        .map(|name| record(filaments, name))
        .collect::<Result<Vec<_>, _>>()?;
    let process_edited = edit_record(process_record, ProfileKind::Process, edits)?;
    let printer_edited = edit_record(printer_record, ProfileKind::Machine, edits)?;
    let slots_edited = slot_records
        .iter()
        .map(|preset| edit_record(preset, ProfileKind::Filament, edits))
        .collect::<Result<Vec<_>, SliceError>>()?;
    // One filament reads the selected preset's parent (5640-5646); several read each slot's
    // (5684-5708). Each selected preset is its own edited copy; the parent stays unedited.
    let filament_groups = if let [only] = slots_edited.as_slice() {
        vec![selected(filaments, slot_records[0], only)?]
    } else {
        slots_edited
            .iter()
            .enumerate()
            .map(|(index, preset)| {
                let parent = groups::filament_parent(preset, slot_records[index], |name| {
                    filaments.find(name).map(|index| &filaments.records[index])
                });
                Ok(Selected {
                    preset,
                    different: groups::filament_diff(
                        parent.map(|parent| &parent.config),
                        &preset.config,
                    )?,
                })
            })
            .collect::<Result<Vec<_>, SliceError>>()?
    };
    let groups = FullFffGroups::collect(
        &selected(processes, process_record, &process_edited)?,
        &filament_groups,
        &selected(printers, printer_record, &printer_edited)?,
    )
    .holding(
        &process_edited,
        &slots_edited.iter().collect::<Vec<_>>(),
        &printer_edited,
    );
    super::super::full_fff_config::apply_preset_values(
        &mut composed.raw,
        &process_edited,
        &printer_edited,
        &slots_edited.iter().collect::<Vec<_>>(),
    )?;
    let settings = &mut composed.profile.settings;
    // 5636, 5679, 5821: each preset's filament_id, inherited along its chain (7793-7817).
    settings.project.gcode.filament_ids = crate::OrcaStrings(
        slots_edited
            .iter()
            .map(|preset| preset.filament_id.clone())
            .collect(),
    );
    // 4207-4208: with no stored types the project takes the printer's default_nozzle_volume_type.
    settings.project.gcode.nozzle_volume_type = settings
        .printer
        .remaining
        .default_nozzle_volume_type
        .clone();
    let types = composed
        .raw
        .get("default_nozzle_volume_type")
        .cloned()
        .unwrap_or_else(|| {
            RawConfigValue::List(
                crate::option_definition("default_nozzle_volume_type")
                    .unwrap()
                    .default_wire_value
                    .split(',')
                    .map(|value| RawConfigValue::Text(value.to_owned()))
                    .collect(),
            )
        });
    composed.raw.insert("nozzle_volume_type".to_owned(), types);
    // PresetBundle.cpp:6145: the plater's sidebar keeps two empty AMS count tables.
    let ams_counts = super::super::window_ams_counts();
    composed
        .raw
        .insert_strings("extruder_ams_count", &ams_counts);
    composed.profile.settings.project.gcode.extruder_ams_count.0 = ams_counts.to_vec();
    Ok((composed, groups))
}

/// A selected preset with its edited draft copy; the parent stays the unedited record.
fn selected<'a>(
    collection: &'a Collection,
    selected_record: &'a PresetRecord,
    edited: &'a PresetRecord,
) -> Result<Selected<'a>, SliceError> {
    let parent = groups::selected_parent(selected_record, edited, &collection.records, |name| {
        collection
            .find(name)
            .map(|index| &collection.records[index])
    });
    Ok(Selected {
        preset: edited,
        different: groups::dirty_options(parent.map(|parent| &parent.config), &edited.config)?,
    })
}

fn edit_record(
    preset: &PresetRecord,
    kind: ProfileKind,
    edits: &[PresetEdit],
) -> Result<PresetRecord, SliceError> {
    let Some(edit) = edits
        .iter()
        .find(|edit| edit.kind == kind && edit.name == preset.name)
    else {
        return Ok(preset.clone());
    };
    let spec = spec(match kind {
        ProfileKind::Process => "process",
        ProfileKind::Machine => "machine",
        ProfileKind::Filament => "filament",
    })?;
    let (config, _): (PresetConfig, _) = draft(&spec, &preset.config, &edit.overrides, None)?;
    let mut edited = preset.clone();
    edited.config = config;
    Ok(edited)
}

fn record<'a>(collection: &'a Collection, name: &str) -> Result<&'a PresetRecord, SliceError> {
    collection
        .find(name)
        .map(|index| &collection.records[index])
        .ok_or_else(|| SliceError::InvalidInput(format!("preset '{name}' is not loaded")))
}

/// The opened selection with the user's chosen preset names substituted for the changed ones.
pub(in crate::profiles) fn with_names(
    selection: &super::super::PresetSelection,
    catalog: &LoadedCatalog,
    names: &ProfileSelection,
) -> Result<super::super::PresetSelection, SliceError> {
    let mut chosen = selection.clone();
    let replace = |state: &mut PresetCollectionState,
                   kind: ProfileKind,
                   name: Option<&str>|
     -> Result<(), SliceError> {
        let Some(name) = name else { return Ok(()) };
        if name == state.selected.name {
            return Ok(());
        }
        let collection = catalog.collection(kind)?;
        let record = record(collection, name)?.clone();
        state.selected = record.clone();
        state.edited = record;
        state.outcome = PresetOutcome::ExistingClean;
        state.dirty = false;
        state.modified = false;
        state.dirty_options.clear();
        state.records = collection.records.clone();
        Ok(())
    };
    replace(&mut chosen.process, ProfileKind::Process, names.process())?;
    replace(&mut chosen.printer, ProfileKind::Machine, names.machine())?;
    for (index, state) in chosen.filaments.iter_mut().enumerate() {
        replace(
            state,
            ProfileKind::Filament,
            names.filaments().get(index).map(String::as_str),
        )?;
    }
    if let Some(first) = chosen.filaments.first().cloned() {
        chosen.filament = first;
    }
    Ok(chosen)
}
