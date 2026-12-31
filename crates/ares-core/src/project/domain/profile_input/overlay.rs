//! Selected-profile overlay onto a raw settings view
//! (`OrcaSlicer.cpp:2750-2812,3155-3161,3259-3271,3301`).

mod cli_bookkeeping;
mod device;
mod filament_slot;
mod identity_slots;
mod machine_switch;
mod variant;

use crate::{
    ProjectSettings, SliceError,
    project::raw_settings::{ProjectSettingsRaw, RawConfigValue},
};

pub(super) use self::machine_switch::{check_variant_change, machine_switch};
use cli_bookkeeping::{DifferentSettingsContext, expression_group_slot};
use filament_slot::overlay_non_variant_filament_vector;
use identity_slots::{inherits_group, name_slot};
use machine_switch::MachineSwitch;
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
    pub(crate) default_bed_type: Option<crate::ProjectBedType>,
    pub(crate) process_sets_bed_type: bool,
}

/// The counts and machine-switch state the overlay needs beyond the
/// selected profile itself.
pub(super) struct OverlayContext<'a> {
    pub(super) slots: FilamentSlots<'a>,
    pub(super) embedded_count: usize,
    pub(super) machine_switch: Option<MachineSwitch>,
    pub(super) cli_bbl_3mf: bool,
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

    pub(super) fn target(self, source: usize) -> usize {
        self.filament_indices.get(source).copied().unwrap_or(source)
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
        cli_bbl_3mf,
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
    // full_fff_config has joined the device options and stores their counts for several filaments only
    // (PresetBundle.cpp:5973-6000, 6076).
    let window = profile.full_fff_config.is_some();
    if window {
        merged.remove(crate::profiles::FILAMENT_DEV_COUNT_KEY);
    }
    for (key, value) in profile_raw.entries() {
        let per_slot = filament_keys.contains(key) && !(window && device::is_key(key));
        if per_slot || dynamic_groups.contains(&key.as_str()) {
            continue;
        }
        merged.insert(key.clone(), value.clone());
    }

    // Filament keys overlay per loaded slot (`OrcaSlicer.cpp:3738-3773`,
    // `Config.hpp:451-472` `set_at(src, index - 1, 0)`): each slot defining a
    // non-variant key resizes via `values.front()` and writes element 0, while
    // slots omitting the key never call `set_at`.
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
                sparse_variants.values(embedded_raw, key.as_str())?
            } else {
                let Some(values) = overlay_non_variant_filament_vector(
                    embedded_raw,
                    filament_raws,
                    slots,
                    key.as_str(),
                )?
                else {
                    continue;
                };
                values
            };
        inserts.push(((*key).clone(), RawConfigValue::List(values)));
    }

    // `OrcaSlicer.cpp:3776-3793`: per-variant keys the loaded preset omits keep
    // the old variants mapped onto the new layout.
    if !filament_raws.is_empty() {
        for key in crate::options::registry::filament_options_with_variant() {
            if filament_keys.iter().any(|loaded| loaded.as_str() == *key)
                || (!embedded_raw.contains_key(key)
                    && !filament_raws.iter().any(|raw| raw.contains_key(key)))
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
        // OrcaSlicer.cpp:3650,3675-3680 writes these keys per loaded filament only.
        // An absent embedded key with no loaded filename stays absent so the
        // full-config default (empty `filament_ids` list) survives to export.
        if len == 0 || (!embedded_raw.contains_key(key) && loaded_span == 0) {
            continue;
        }
        let values = (0..len)
            .map(|index| {
                let name = slots.source(index).and_then(|source| loaded.get(source));
                if key == "filament_ids" && name.is_none() {
                    // OrcaSlicer.cpp:3616-3622 sets filament_ids from
                    // load_filaments_id for each loaded/refreshed entry only; a
                    // slot without a loaded profile keeps the value already in
                    // m_print_config (including a retained refresh's id).
                    return merged
                        .get(key)
                        .and_then(|value| value.element(index))
                        .cloned()
                        .unwrap_or_else(|| name_slot(embedded_raw, key, name, index));
                }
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
                .map(|names| names.process_column(cli_bbl_3mf))
                .transpose()?
                .flatten(),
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

    if !window {
        device::apply(
            &mut merged,
            filament_raws,
            selected > 0 && selected == embedded_count,
        )?;
    }
    Ok(merged)
}
