//! Selected-profile overlay onto a raw settings view
//! (`OrcaSlicer.cpp:2750-2812,3155-3161,3259-3271,3301`).

mod cli_bookkeeping;
mod device;
mod filament_slot;
mod identity_slots;
mod variant;

use crate::{
    ProjectSettings, SliceError,
    project::raw_settings::{ProjectSettingsRaw, RawConfigValue},
};

use cli_bookkeeping::{DifferentSettingsContext, expression_group_slot};
use filament_slot::filament_slot;
use identity_slots::{inherits_group, name_slot};
use variant::SparseVariants;

/// The selected profile's composed pieces shared by the STL and 3MF
/// entries: resolved typed settings, the chain-expanded presence view, and
/// one merged raw per selected filament.
pub(crate) struct SelectedProfile<'a> {
    pub(crate) settings: &'a ProjectSettings,
    pub(crate) profile_raw: &'a ProjectSettingsRaw,
    pub(crate) filament_raws: &'a [ProjectSettingsRaw],
    /// CLI composite entries set this; the 3MF overlay checks the embedded
    /// `post_process` before applying profiles (O5).
    pub(crate) validate_post_process: bool,
    pub(crate) enable_timelapse: bool,
    pub(crate) load_names: Option<&'a crate::project_slice::compatibility::LoadedPresetNames>,
    pub(crate) retained_refresh: Option<crate::profiles::ProjectPresetRefresh<'a>>,
    pub(crate) full_fff_config: Option<&'a crate::profiles::FullFffGroups>,
}

/// The selected-profile overlay onto a raw settings view:
/// non-filament keys overwrite, filament keys fill per loaded slot, and
/// the identity/dynamic-group keys are rebuilt (`OrcaSlicer.cpp:2750-2812,
/// 3155-3161,3259-3271,3301`). `merged` seeds from the embedded view and
/// is returned with every profile-supplied key applied.
/// The `machine_switch` state the merge consumes
/// (`OrcaSlicer.cpp:2622-2640`): an incompatible loaded machine with no
/// loaded process forces compatibility, and the config-application stage
/// records the switch. `rename_process` carries the `is_bbl_3mf` gate of
/// the `"(auto)"` preset rename (`:2660-2702`).
pub(super) struct MachineSwitch {
    pub(super) system_name: String,
    pub(super) rename_process: bool,
}

/// `OrcaSlicer.cpp:2622-2640,2585-2596`: the merge-side machine-switch —
/// a loaded machine (typed `printer_settings_id` non-empty) with no
/// loaded process, differing from the embedded printer, and not already
/// listed in the embedded `print_compatible_printers`. The `-17`
/// rejection adjudication itself stays in `project_slice/compatibility.rs`.
pub(super) fn machine_switch(
    embedded_raw: &ProjectSettingsRaw,
    settings: &ProjectSettings,
    profile_raw: &ProjectSettingsRaw,
    load_names: Option<&crate::project_slice::compatibility::LoadedPresetNames>,
    (bbl_family_3mf, cli_bbl_3mf): (bool, bool),
) -> Result<Option<MachineSwitch>, SliceError> {
    if !bbl_family_3mf {
        return Ok(None);
    }
    let loaded_process = load_names.map_or(
        !settings.project.preset.print_settings_id.0.is_empty(),
        |names| names.process.is_some(),
    );
    if loaded_process {
        return Ok(None);
    }
    let embedded_printer = embedded_raw
        .get("printer_settings_id")
        .and_then(|value| value.element(0))
        .and_then(|value| match value {
            crate::project::raw_settings::RawConfigValue::Text(text) => Some(text.as_str()),
            _ => None,
        })
        .unwrap_or_default();
    if embedded_printer.is_empty() {
        return Ok(None);
    }
    let (loaded_machine, system_name) = match load_names.and_then(|names| names.machine.as_ref()) {
        Some(machine) => (machine.name.as_str(), machine.system_name()),
        None => {
            let name = settings.project.preset.printer_settings_id.0.as_str();
            (name, name)
        }
    };
    if loaded_machine.is_empty() || loaded_machine == embedded_printer {
        return Ok(None);
    }
    // `OrcaSlicer.cpp:2941`: the embedded process must be compatible with the
    // loaded machine via `is_compatible_with_printer`, not just by name.
    if crate::project_slice::compatibility::retained_process_compatible(
        embedded_raw,
        profile_raw,
        system_name,
    )? {
        return Ok(None);
    }
    Ok(Some(MachineSwitch {
        system_name: system_name.to_owned(),
        rename_process: cli_bbl_3mf,
    }))
}

/// The counts and machine-switch state the overlay needs beyond the
/// selected profile itself.
pub(super) struct OverlayContext<'a> {
    pub(super) slots: FilamentSlots<'a>,
    pub(super) embedded_count: usize,
    pub(super) machine_switch: Option<MachineSwitch>,
}

#[derive(Clone, Copy)]
pub(super) struct FilamentSlots<'a> {
    pub(super) selected: usize,
    pub(super) filament_indices: &'a [usize],
}

impl FilamentSlots<'_> {
    fn source(self, slot: usize) -> Option<usize> {
        if self.filament_indices.is_empty() {
            (slot < self.selected).then_some(slot)
        } else {
            self.filament_indices.binary_search(&slot).ok()
        }
    }
}

pub(super) fn merged_profile_raw(
    embedded_raw: &ProjectSettingsRaw,
    mut merged: ProjectSettingsRaw,
    profile: &SelectedProfile<'_>,
    context: OverlayContext<'_>,
) -> Result<ProjectSettingsRaw, SliceError> {
    let SelectedProfile {
        settings,
        profile_raw,
        filament_raws,
        ..
    } = profile;
    let OverlayContext {
        slots,
        embedded_count,
        machine_switch,
    } = context;
    let selected = slots.selected;
    let sparse_variants = SparseVariants::new(embedded_raw, filament_raws, embedded_count, slots);
    let filament_keys: std::collections::BTreeSet<&String> = filament_raws
        .iter()
        .flat_map(|raw| raw.entries().map(|(key, _)| key))
        .collect();
    // Dynamic groups whose slot layout follows the embedded filament
    // count; they are rebuilt below.
    let dynamic_groups = [
        "different_settings_to_system",
        "inherits_group",
        "compatible_machine_expression_group",
        "compatible_process_expression_group",
    ];
    for (key, value) in profile_raw.entries() {
        if filament_keys.contains(key) || dynamic_groups.contains(&key.as_str()) {
            continue;
        }
        merged.insert(key.clone(), value.clone());
    }

    // Filament keys overlay per loaded slot (`set_at(src, index - 1, 0)`):
    // supplied slots take the filament's first element, the rest keep the
    // embedded element (front-copy for growth, `Config.hpp:427-447`). A key
    // absent from the embedded config leaves `Null` placeholders in slots
    // no filament supplies; Orca-exported projects embed the full config,
    // so that case is bounded to synthetic inputs.
    let mut inserts: Vec<(String, RawConfigValue)> = Vec::new();
    for key in &filament_keys {
        if device::is_key(key) {
            continue;
        }
        // OrcaSlicer.cpp:3734-3738 skips scalar options in a loaded filament config.
        if crate::options::registry::option_definition(key).is_some_and(|definition| {
            matches!(
                definition.kind,
                crate::options::registry::OptionValueKind::String
                    | crate::options::registry::OptionValueKind::Bool
                    | crate::options::registry::OptionValueKind::Enum
                    | crate::options::registry::OptionValueKind::Float
                    | crate::options::registry::OptionValueKind::FloatOrPercent
                    | crate::options::registry::OptionValueKind::Percent
                    | crate::options::registry::OptionValueKind::Int
            )
        }) {
            continue;
        }
        let values =
            if crate::options::registry::filament_options_with_variant().contains(&key.as_str()) {
                sparse_variants.values(embedded_raw, key)?
            } else {
                let embedded_len = embedded_raw
                    .get(key.as_str())
                    .map_or(0, RawConfigValue::len);
                let loaded_len = if slots.filament_indices.is_empty() {
                    selected
                } else {
                    let source = filament_raws
                        .iter()
                        .rposition(|raw| raw.get(key).is_some())
                        .expect("each filament key comes from at least one loaded file");
                    slots.filament_indices[source] + 1
                };
                let len = embedded_len.max(loaded_len);
                (0..len)
                    .map(|index| {
                        let loaded = slots.source(index).map(|source| &filament_raws[source]);
                        filament_slot(embedded_raw, loaded, key, index)
                    })
                    .collect::<Result<Vec<_>, _>>()?
            };
        inserts.push(((*key).clone(), RawConfigValue::List(values)));
    }

    // `OrcaSlicer.cpp:3776-3793`: per-variant keys the loaded preset omits keep
    // the old variants mapped onto the new layout.
    if !filament_raws.is_empty() {
        for key in crate::options::registry::filament_options_with_variant() {
            if filament_keys.iter().any(|loaded| loaded.as_str() == *key)
                || embedded_raw.get(key).is_none()
            {
                continue;
            }
            let values = sparse_variants.values(embedded_raw, key)?;
            inserts.push(((*key).to_owned(), RawConfigValue::List(values)));
        }
    }

    // Settings IDs (`:2048,:2088,:3155-3158`) carry the selected names into
    // the covered slots; the tail keeps embedded entries. A not-loaded
    // kind keeps its empty name (`:2009-2106` arms run per loaded file),
    // so the embedded identity entry is retained untouched.
    if !settings.project.preset.printer_settings_id.0.is_empty() {
        inserts.push((
            "printer_settings_id".to_owned(),
            RawConfigValue::Text(settings.project.preset.printer_settings_id.0.clone()),
        ));
    }
    if !settings.project.preset.print_settings_id.0.is_empty() {
        inserts.push((
            "print_settings_id".to_owned(),
            RawConfigValue::Text(settings.project.preset.print_settings_id.0.clone()),
        ));
    } else if machine_switch
        .as_ref()
        .is_some_and(|switch| switch.rename_process)
    {
        // `OrcaSlicer.cpp:2660-2702`: the bbl machine-switch renames the
        // retained embedded process preset with the `"(auto)"` suffix and
        // writes it into the config (`:2700-2702`).
        let renamed = name_slot(embedded_raw, "print_settings_id", None, 0);
        if let RawConfigValue::Text(name) = renamed {
            inserts.push((
                "print_settings_id".to_owned(),
                RawConfigValue::Text(format!("{name}(auto)")),
            ));
        }
    }
    for (key, loaded) in [
        (
            "filament_settings_id",
            &settings.project.preset.filament_settings_id.0,
        ),
        ("filament_ids", &settings.project.gcode.filament_ids.0),
    ] {
        let embedded_len = embedded_raw.get(key).map_or(0, RawConfigValue::len);
        let loaded_span = if slots.filament_indices.is_empty() {
            slots.selected
        } else {
            slots.filament_indices.last().map_or(0, |slot| slot + 1)
        };
        let len = embedded_len.max(embedded_count).max(loaded_span);
        // OrcaSlicer.cpp:3593-3622 writes these keys per loaded filament only.
        if len == 0 && !embedded_raw.contains_key(key) {
            continue;
        }
        let values = (0..len)
            .map(|index| {
                let name = slots.source(index).and_then(|source| loaded.get(source));
                name_slot(embedded_raw, key, name, index)
            })
            .collect();
        inserts.push((key.to_owned(), RawConfigValue::List(values)));
    }
    // `:2980-2984`: the loaded process's `compatible_printers` overwrites
    // `print_compatible_printers` even when it is absent or empty; with no
    // process loaded the embedded list is retained untouched — except the
    // machine-switch append (`:3051`), which pushes the loaded machine's
    // system name onto the embedded list.
    if !settings.project.preset.print_settings_id.0.is_empty() {
        inserts.push((
            "print_compatible_printers".to_owned(),
            RawConfigValue::List(
                settings
                    .project
                    .preset
                    .print_compatible_printers
                    .0
                    .iter()
                    .map(|value| RawConfigValue::Text(value.clone()))
                    .collect(),
            ),
        ));
    } else if let Some(system_name) = machine_switch
        .as_ref()
        .map(|switch| switch.system_name.clone())
    {
        let len = embedded_raw
            .get("print_compatible_printers")
            .map_or(0, RawConfigValue::len);
        let mut values = (0..len)
            .map(|index| {
                embedded_raw
                    .get("print_compatible_printers")
                    .and_then(|value| value.element(index))
                    .cloned()
                    .unwrap_or_else(|| RawConfigValue::Text(String::new()))
            })
            .collect::<Vec<_>>();
        values.push(RawConfigValue::Text(system_name));
        inserts.push((
            "print_compatible_printers".to_owned(),
            RawConfigValue::List(values),
        ));
    }
    // The selected CLI filament path rebuilds this index after variant replacement
    // (`OrcaSlicer.cpp:3510–3545`, final reconstruction at `3823–3845`).
    if selected > 0 {
        inserts.push((
            "filament_self_index".to_owned(),
            RawConfigValue::List(sparse_variants.self_index()),
        ));
    }
    let loaded_kinds = (
        !settings.project.preset.print_settings_id.0.is_empty(),
        !settings.project.preset.printer_settings_id.0.is_empty(),
    );
    if let Some(group) = inherits_group(
        profile_raw,
        embedded_raw,
        embedded_count,
        slots,
        loaded_kinds,
    ) {
        inserts.push(("inherits_group".to_owned(), group));
    }
    inserts.push(
        DifferentSettingsContext {
            embedded: merged.get("different_settings_to_system"),
            len: embedded_count + 2,
            slots,
            loaded_kinds,
            switch_compatible_printers: machine_switch.is_some(),
            loaded_process: profile
                .load_names
                .and_then(|names| names.process_different.as_deref()),
            machine_different: profile
                .load_names
                .and_then(|names| names.machine_different.as_deref()),
            filament_different: profile
                .load_names
                .map_or(&[][..], |names| names.filament_different.as_slice()),
        }
        .entry(),
    );
    // `:3259-3271`: expression groups reserve process/machine slots;
    // loaded filament conditions fill the embedded-count-indexed middle.
    for (key, len, offset) in [
        ("compatible_machine_expression_group", embedded_count + 2, 1),
        ("compatible_process_expression_group", embedded_count, 0),
    ] {
        let Some(group) = profile_raw.get(key) else {
            continue;
        };
        let values = (0..len)
            .map(|index| expression_group_slot(group, embedded_raw.get(key), index, offset, slots))
            .collect();
        inserts.push((key.to_owned(), RawConfigValue::List(values)));
    }

    for (key, value) in inserts {
        merged.insert(key, value);
    }

    device::apply(
        &mut merged,
        filament_raws,
        selected > 0 && selected == embedded_count,
    )?;
    Ok(merged)
}
