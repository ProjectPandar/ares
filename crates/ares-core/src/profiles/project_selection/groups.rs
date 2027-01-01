//! The group vectors `PresetBundle::full_fff_config` collects over the selected presets
//! (PresetBundle.cpp:5571-5595, 5628-5647, 5673-5712, 5778-5788) and stores only when some entry is
//! non-empty (5823-5841), with the keys it erases (5791-5797).

use super::{PresetRecord, config::PresetConfig};
use crate::{
    ProfileKind, SliceError,
    project::raw_settings::{ProjectSettingsRaw, RawConfigValue},
};

/// PresetBundle.cpp:5515-5518 `ignore_settings_list`.
const IGNORED: [&str; 4] = [
    "inherits",
    "print_settings_id",
    "filament_settings_id",
    "printer_settings_id",
];

/// PresetBundle.cpp:5791-5797: the keys the print and filament presets clash on, and
/// `different_settings_to_system`, which the collected group replaces.
const ERASED: [&str; 6] = [
    "compatible_prints",
    "compatible_prints_condition",
    "compatible_printers",
    "compatible_printers_condition",
    "inherits",
    "different_settings_to_system",
];

/// One preset full_fff_config reads, with its `different_settings_to_system` entry.
pub(in crate::profiles) struct Selected<'a> {
    pub(in crate::profiles) preset: &'a PresetRecord,
    pub(in crate::profiles) different: String,
}

/// PresetBundle.cpp:124-172 `s_project_options`: full_fff_config takes these from the project config
/// over the presets (5542).
pub(in crate::profiles) const PROJECT_OPTIONS: [&str; 25] = [
    "flush_volumes_vector",
    "flush_volumes_matrix",
    "filament_colour",
    "filament_colour_type",
    "filament_multi_colour",
    "wipe_tower_x",
    "wipe_tower_y",
    "curr_bed_type",
    "flush_multiplier",
    "flush_multiplier_fast",
    "prime_volume_mode",
    "nozzle_volume_type",
    "filament_map_mode",
    "filament_map",
    "filament_volume_map",
    "filament_nozzle_map",
    "has_filament_switcher",
    "enable_filament_dynamic_map",
    "filament_is_mixed",
    "filament_mixed_components",
    "filament_mixed_sublayer_ratios",
    "filament_mixed_gradient",
    "filament_mixed_gradient_range",
    "filament_mixed_gradient_curve",
    "filament_mixed_gradient_per_part",
];

/// The groups full_fff_config collects, in `FullFffGroups` order.
const GROUPS: [&str; 5] = [
    "compatible_machine_expression_group",
    "compatible_process_expression_group",
    "inherits_group",
    "different_settings_to_system",
    "print_compatible_printers",
];

/// The collected groups; `apply` writes them over the loaded config and `store` keeps those
/// full_fff_config stores.
#[derive(Debug)]
pub(crate) struct FullFffGroups {
    groups: [Vec<String>; 5],
    /// Preset options the loaded config lacks, which full_fff_config holds.
    held: ProjectSettingsRaw,
}

impl FullFffGroups {
    pub(in crate::profiles) fn collect(
        process: &Selected<'_>,
        filaments: &[Selected<'_>],
        printer: &Selected<'_>,
    ) -> Self {
        let text = |preset: &PresetRecord, key: &str| preset.config.string(key);
        let mut machine_conditions = vec![text(process.preset, "compatible_printers_condition")];
        let mut process_conditions = Vec::with_capacity(filaments.len());
        let mut inherits = vec![text(process.preset, "inherits")];
        let mut different = vec![process.different.clone()];
        for filament in filaments {
            machine_conditions.push(text(filament.preset, "compatible_printers_condition"));
            process_conditions.push(text(filament.preset, "compatible_prints_condition"));
            inherits.push(text(filament.preset, "inherits"));
            different.push(filament.different.clone());
        }
        // Printers have no compatible_printers_condition entry (5778-5780).
        inherits.push(text(printer.preset, "inherits"));
        different.push(printer.different.clone());
        let print_compatible = super::strings(&process.preset.config.0, "compatible_printers");
        Self {
            groups: [
                machine_conditions,
                process_conditions,
                inherits,
                different,
                print_compatible,
            ],
            held: ProjectSettingsRaw::default(),
        }
    }

    /// full_fff_config applies the selected presets, each loaded over its default preset, so it
    /// holds every option of each kind: scalars from the first filament, vectors joined over the
    /// filaments (PresetBundle.cpp:5536-5542, 5721-5774). The G-code prints every key the config
    /// holds but the banned and nil ones (GCode.cpp:8305-8370); `apply` adds the absent keys the
    /// export would not print by default.
    pub(in crate::profiles) fn holding(
        mut self,
        process: &PresetRecord,
        filaments: &[&PresetRecord],
        printer: &PresetRecord,
    ) -> Self {
        let list = |preset: &PresetRecord, key: &str| match preset.config.0.get(key) {
            Some(RawConfigValue::List(values)) => values.clone(),
            _ => Vec::new(),
        };
        let filament = filaments[0].config.0.entries().map(|(key, value)| {
            let value = match value {
                RawConfigValue::List(_) => RawConfigValue::List(
                    filaments
                        .iter()
                        .flat_map(|preset| list(preset, key))
                        .collect(),
                ),
                value => value.clone(),
            };
            (key.clone(), value)
        });
        let presets = process.config.0.entries().chain(printer.config.0.entries());
        for (key, value) in presets
            .map(|(key, value)| (key.clone(), value.clone()))
            .chain(filament)
        {
            let held = crate::option_definition(&key)
                .is_some_and(|definition| !definition.full_config_default);
            if held
                && ![ERASED.as_slice(), &GROUPS, &PROJECT_OPTIONS]
                    .iter()
                    .any(|keys| keys.contains(&key.as_str()))
            {
                self.held.insert(key, value);
            }
        }
        self
    }

    /// full_fff_config holds the filament values of the selected presets alone, joined in slot
    /// order (PresetBundle.cpp:5924-5952, 6028-6069, 6122-6124): `loaded` keeps none of its own.
    pub(crate) fn replace_filament_values(
        loaded: &mut ProjectSettingsRaw,
        selected: &ProjectSettingsRaw,
    ) {
        for key in crate::profiles::project_refresh::keys::names(ProfileKind::Filament).chain([
            "filament_self_index",
            "filament_settings_id",
            "filament_ids",
        ]) {
            match selected.get(key) {
                Some(value) => loaded.insert(key.to_owned(), value.clone()),
                None => loaded.remove(key),
            }
        }
    }

    pub(crate) fn apply(&self, raw: &mut ProjectSettingsRaw) {
        for key in ERASED {
            raw.remove(key);
        }
        for (key, values) in GROUPS.iter().zip(&self.groups) {
            raw.insert_strings(key, values);
        }
        for (key, value) in self.held.entries() {
            if !raw.contains_key(key) {
                raw.insert(key.clone(), value.clone());
            }
        }
    }

    /// PresetBundle.cpp:5823-5841: a group is stored only when some entry is non-empty. It runs
    /// after the edits, which the plater holds before full_fff_config collects the groups.
    pub(crate) fn store(raw: &mut ProjectSettingsRaw) {
        for key in GROUPS {
            if super::strings(raw, key).iter().all(String::is_empty) {
                raw.remove(key);
            }
        }
    }
}

/// `PresetCollection::get_selected_preset_parent` (Preset.cpp:3770-3793, 3815-3824): the
/// selected preset itself when it is its own base, else the preset the edited copy inherits, else
/// the default preset unless the selected one is external.
pub(in crate::profiles) fn selected_parent<'a>(
    selected: &'a PresetRecord,
    edited: &PresetRecord,
    records: &'a [PresetRecord],
    find: impl Fn(&str) -> Option<&'a PresetRecord>,
) -> Option<&'a PresetRecord> {
    if selected.system || selected.default || selected.config.string("inherits").is_empty() {
        return Some(selected);
    }
    match edited.config.string("inherits").as_str() {
        "" if selected.external => None,
        "" => records.first(),
        inherits => find(inherits),
    }
}

/// The parent of a filament slot when several are selected (PresetBundle.cpp:5684-5694): a system
/// or default preset is its own, read unedited when it is the selected one; another preset's is
/// the one it inherits.
pub(in crate::profiles) fn filament_parent<'a>(
    preset: &'a PresetRecord,
    selected: &'a PresetRecord,
    find: impl Fn(&str) -> Option<&'a PresetRecord>,
) -> Option<&'a PresetRecord> {
    if preset.system || preset.default {
        return Some(selected);
    }
    match preset.config.string("inherits").as_str() {
        "" => None,
        inherits => find(inherits),
    }
}

/// `dirty_options_without_option_list(edited, parent, ignore_settings_list)` as one
/// `different_settings_to_system` entry (Preset.cpp:4242-4268, PresetBundle.cpp:5590-5594).
pub(in crate::profiles) fn dirty_options(
    parent: Option<&PresetConfig>,
    edited: &PresetConfig,
) -> Result<String, SliceError> {
    let Some(parent) = parent else {
        return Ok(String::new());
    };
    let mut keys = parent.dirty(edited)?.1;
    keys.retain(|key| !IGNORED.contains(&key.as_str()));
    Ok(entry(keys))
}

/// The project-level values `PresetBundle::load_config_file_config` keeps in `project_config`.
pub(in crate::profiles) fn project_options(raw: &ProjectSettingsRaw) -> ProjectSettingsRaw {
    let mut options = ProjectSettingsRaw::default();
    for key in PROJECT_OPTIONS.into_iter().chain(["extruder_nozzle_stats"]) {
        if let Some(value) = raw.get(key) {
            options.insert(key.to_owned(), value.clone());
        }
    }
    options
}

/// OrcaSlicer.cpp:2192–2202,2260,2345: common typed keys after `normalize_fdm()`
/// before the project overlay.
pub(in crate::profiles) fn cli_different_settings(
    resolved: &std::collections::BTreeMap<String, RawConfigValue>,
    parent: &ProjectSettingsRaw,
) -> Result<String, SliceError> {
    let mut normalized = ProjectSettingsRaw::default();
    normalized.extend(
        resolved
            .iter()
            .map(|(key, value)| (key.clone(), value.clone())),
    );
    crate::options::project_fdm_normalization::normalize_fdm(&mut normalized);
    let mut keys = Vec::new();
    for (key, value) in normalized.entries() {
        if IGNORED.contains(&key.as_str())
            || matches!(
                key.as_str(),
                "compatible_printers"
                    | "compatible_prints"
                    | "compatible_printers_condition"
                    | "compatible_prints_condition"
            )
            || crate::option_definition(key).is_none()
        {
            continue;
        }
        if let Some(base) = parent.get(key)
            && value != base
            && !super::config::typed(key, value)?.same(&super::config::typed(key, base)?)
        {
            keys.push(key.clone());
        }
    }
    Ok(entry(keys))
}

/// A filament slot's entry when several are selected: `cfg.diff(parent)` without the
/// compatible-key presence check (PresetBundle.cpp:5692-5708).
pub(in crate::profiles) fn filament_diff(
    parent: Option<&PresetConfig>,
    preset: &PresetConfig,
) -> Result<String, SliceError> {
    let Some(parent) = parent else {
        return Ok(String::new());
    };
    Ok(entry(preset.diff(parent)?))
}

fn entry(mut keys: Vec<String>) -> String {
    keys.retain(|key| !IGNORED.contains(&key.as_str()));
    keys.iter()
        .map(|key| crate::options::escape_string_vector_element(key, keys.len()))
        .collect::<Vec<_>>()
        .join(";")
}
