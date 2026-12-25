use std::collections::BTreeSet;

use super::super::{ProfileKind, preset_normalization};
use super::{PresetLookup, filament, keys, native::LoadedFilaments};
use crate::{
    SliceError,
    options::overrides::dirty_columns,
    project::raw_settings::{ProjectSettingsRaw, RawConfigValue},
};

// `OrcaSlicer.cpp:668–669`: filament members require their own merge branch.
const GCODES_KEY_SET: [&str; 12] = [
    "machine_start_gcode",
    "machine_end_gcode",
    "machine_pause_gcode",
    "change_filament_gcode",
    "before_layer_change_gcode",
    "layer_change_gcode",
    "template_custom_gcode",
    "printing_by_object_gcode",
    "time_lapse_gcode",
    "wrapping_detection_gcode",
    "filament_start_gcode",
    "filament_end_gcode",
];
const MACHINE_GCODES: &[&str] = GCODES_KEY_SET.split_at(10).0;

use columns::drop_compatible_printers;
mod columns;
mod resolved;
mod system_names;
pub(crate) use system_names::SystemNames;
pub(super) use system_names::printable_size;

pub(in crate::profiles) use columns::strings;
pub(in crate::profiles) use resolved::{resolved_preset_config, system_config};

pub(super) fn is_gcode_key(key: &str) -> bool {
    GCODES_KEY_SET.contains(&key)
}

pub(super) enum RefreshScope<'a> {
    Project(Option<&'a crate::ProjectSettings>),
    ProjectMachineProcess(Option<&'a crate::ProjectSettings>),
    Filaments(Option<LoadedFilaments<'a>>),
}

pub(super) fn refresh(
    lookup: PresetLookup<'_>,
    project: &ProjectSettingsRaw,
    uptodate: bool,
    scope: RefreshScope<'_>,
) -> Result<(ProjectSettingsRaw, bool), SliceError> {
    let names = strings(project, "filament_settings_id");
    let inherited = SystemNames::from_raw(project)?;
    let columns = "different_settings_to_system";
    let mut dirty = strings(project, columns);
    // Replacement bookkeeping must not turn a keep-project refresh into an opt-in refresh.
    let has_dirty = |keys: &[String]| keys.iter().any(|entry| !entry.is_empty());
    let refresh_unlisted = uptodate
        || match scope {
            RefreshScope::Filaments(Some(loaded)) => has_dirty(&strings(loaded.saved, columns)),
            _ => has_dirty(&dirty),
        };
    let mut result = project.clone();
    let mut retained_thumbnails = false;
    // CLI:3167–3200: machine and process refresh, not replacement selection.
    let supplied = match scope {
        RefreshScope::Project(selected) | RefreshScope::ProjectMachineProcess(selected) => {
            selected.map(|selected| &selected.project.preset)
        }
        RefreshScope::Filaments(loaded) => loaded.map(|loaded| &loaded.settings.project.preset),
    };
    let mut dirty_changed = uptodate
        && supplied.is_none_or(|p| p.print_settings_id.0.is_empty())
        && drop_compatible_printers(&mut dirty)?;
    let mut dirty_out = dirty.clone();
    for (kind, identity_key, slot, replaced) in [
        (
            ProfileKind::Machine,
            "printer_settings_id",
            names.len() + 1,
            supplied.is_some_and(|p| !p.printer_settings_id.0.is_empty()),
        ),
        (
            ProfileKind::Process,
            "print_settings_id",
            0,
            supplied.is_some_and(|p| !p.print_settings_id.0.is_empty()),
        ),
    ] {
        if replaced || matches!(scope, RefreshScope::Filaments(_)) {
            continue;
        }
        let identity = strings(project, identity_key);
        let name = identity.first().map(String::as_str).unwrap_or("");
        let name = if kind == ProfileKind::Machine {
            inherited.printer(name)
        } else {
            inherited.process(name)
        };
        if name.is_empty() {
            continue;
        }
        let native_file_name = uptodate
            .then(|| lookup.native_file_name(kind, slot))
            .flatten();
        // CLI:3182-3185: a resolver miss keeps the project's values.
        let Some(mut system) = lookup.system(kind, name, slot)? else {
            continue;
        };
        let skip_gcodes = native_file_name.is_some() && lookup.skip_modified_gcodes();
        // CLI:3216-3222,3348-3365 decode only authored overrides for flat
        // refresh files; `load_project_preset` (`:3179`) adds identity keys.
        let mut protected = if native_file_name.is_some() {
            authored_dirty_keys(&dirty, slot)?
        } else {
            dirty_keys(&dirty, slot)?
        };
        let explicit_count_changed = native_file_name.is_some()
            && super::super::project_selection::variants::variant_count_changed(
                project, &system, kind,
            );
        if let Some(config_name) = native_file_name {
            // CLI:2561,2615,2644,2684 stage `config_name` onto the preset's
            // settings ID before `update_full_config` (`:3099-3161`).
            system.insert(
                identity_key.to_owned(),
                RawConfigValue::Text(config_name.to_owned()),
            );
        }
        // `load_default_gcodes_to_config` (CLI:671–709,3239,3389) supplies
        // defaults for absent machine scripts in nonempty Native config;
        // TYPE_PRINT adds none.
        let defaultable_scripts =
            if skip_gcodes && kind == ProfileKind::Machine && system.entries().next().is_some() {
                MACHINE_GCODES
            } else {
                &[]
            };
        for &key in defaultable_scripts {
            if protected.contains(key)
                && !system.contains_key(key)
                && let Some(value) = keys::default_value(key)?
            {
                system.insert(key.to_owned(), value);
            }
        }
        let mut released = false;
        for (key, value) in system.entries() {
            let skip_bookkeeping = if native_file_name.is_some() {
                matches!(
                    key.as_str(),
                    "inherits"
                        | "compatible_printers"
                        | "compatible_prints"
                        | "model_id"
                        | "dev_model_name"
                )
            } else {
                bookkeeping(key)
            };
            if skip_bookkeeping || (connection(key) && native_file_name.is_none()) {
                continue;
            }
            if skip_gcodes && is_gcode_key(key) {
                released |= protected.remove(key);
            }
            let kept = if native_file_name.is_some() {
                protected.contains(key.as_str())
            } else {
                project.contains_key(key) && (!refresh_unlisted || protected.contains(key.as_str()))
            };
            // OrcaSlicer.cpp:3118-3131: set_with_restore then falls through
            // to the target copy when the variant layout changed.
            if kept
                && explicit_count_changed
                && super::super::project_selection::variants::is_variant_key(kind, key)
            {
                result.insert(key.clone(), value.clone());
            }
            if kept {
                continue;
            }
            // CLI:3188–3193 compares loaded options, not archive strings.
            retained_thumbnails |= kind == ProfileKind::Machine && key == "thumbnails";
            result.insert(key.clone(), value.clone());
        }
        if native_file_name.is_none() {
            super::super::project_selection::variants::merge_dirty_variants(
                &mut result,
                project,
                &system,
                &protected,
                kind,
            )?;
        } else if kind == ProfileKind::Process {
            // OrcaSlicer.cpp:2611-2612,3366 copies the refreshed process's
            // compatible_printers into the print_compatible_printers column.
            result.insert(
                "print_compatible_printers".to_owned(),
                system
                    .get("compatible_printers")
                    .cloned()
                    .unwrap_or(RawConfigValue::List(Vec::new())),
            );
        }
        if released {
            // CLI:3244–3253,3394–3403 serialize the remaining authored set.
            dirty_out[slot] = dirty_columns::encode(protected.into_iter().collect())?;
            dirty_changed = true;
        }
    }
    let machine_process = matches!(scope, RefreshScope::ProjectMachineProcess(_));
    // CLI:2295,2693,2793: a supplied named machine skips catalog filament refresh
    // (but still allows Native --uptodate-filaments / filament_full files);
    // explicit --load-filaments replaces instead of refreshing.
    let machine_replaced = supplied.is_some_and(|p| !p.printer_settings_id.0.is_empty());
    if (machine_process && !uptodate)
        || (matches!(scope, RefreshScope::Project(_))
            && supplied.is_some_and(|p| !p.filament_settings_id.0.is_empty()))
        || (machine_replaced
            && !machine_process
            && matches!(
                lookup,
                PresetLookup::Catalog { .. } | PresetLookup::CatalogHandle { .. }
            ))
    {
        if dirty_changed {
            result.insert_strings(columns, &dirty_out);
        }
        return Ok((result, retained_thumbnails));
    }
    let mut filaments = names
        .iter()
        .enumerate()
        .map(|(slot, name)| {
            let name = inherited.filament(slot, name);
            // CLI:2805–2807: a resolver miss keeps the imported filament slot.
            if name.is_empty() || machine_process || lookup.filament_replaced(slot) {
                Ok(None)
            } else if machine_replaced {
                Ok(lookup.native_file(ProfileKind::Filament, slot))
            } else {
                lookup.system(ProfileKind::Filament, name, slot)
            }
        })
        .collect::<Result<Vec<_>, SliceError>>()?;
    let self_source = match &scope {
        RefreshScope::Filaments(Some(loaded)) => loaded.saved,
        _ => project,
    };
    // OrcaSlicer.cpp:2793-2818: system-refreshed project filaments carry their
    // saved slot's `filament_ids` entry (or `""` when shorter than the count).
    let project_ids = strings(project, "filament_ids");
    let filament_ids = filaments
        .iter()
        .enumerate()
        .map(|(slot, refreshed)| {
            lookup.filament_id(slot).map(str::to_owned).or_else(|| {
                refreshed
                    .is_some()
                    .then(|| project_ids.get(slot).cloned().unwrap_or_default())
            })
        })
        .collect::<Vec<_>>();
    filament::apply(
        &mut result,
        (project, self_source),
        &mut filaments,
        (&dirty, &mut dirty_out, &mut dirty_changed),
        (
            refresh_unlisted,
            uptodate,
            lookup.skip_modified_gcodes(),
            &filament_ids,
        ),
    )?;
    if let RefreshScope::Filaments(Some(loaded)) = scope {
        loaded.apply_devices(&mut result, &filaments)?;
    }
    if dirty_changed {
        result.insert_strings(columns, &dirty_out);
    }
    Ok((result, retained_thumbnails))
}

// Config.cpp:1149 converts authored JSON before preset defaults and inheritance.
pub(in crate::profiles) fn normalize_authored_thumbnails(
    raw: &mut ProjectSettingsRaw,
) -> Result<(), SliceError> {
    let Some(value) = raw.get("thumbnails") else {
        return Ok(());
    };
    let mut authored = ProjectSettingsRaw::default();
    authored.insert("thumbnails".to_owned(), value.clone());
    if let Some(format) = raw.get("thumbnails_format") {
        authored.insert("thumbnails_format".to_owned(), format.clone());
    }
    authored
        .normalize_scalar_arrays()
        .map_err(SliceError::InvalidInput)?;
    authored.normalize_loaded_composites();
    raw.insert(
        "thumbnails".to_owned(),
        authored.get("thumbnails").unwrap().clone(),
    );
    Ok(())
}

pub(super) fn authored_dirty_keys(
    dirty: &[String],
    slot: usize,
) -> Result<BTreeSet<String>, SliceError> {
    let token = dirty.get(slot).map(String::as_str).unwrap_or("");
    crate::options::unescape_strings_cstyle(token)
        .map(|keys| keys.into_iter().collect())
        .map_err(SliceError::InvalidInput)
}

pub(in crate::profiles) fn dirty_keys(
    dirty: &[String],
    slot: usize,
) -> Result<BTreeSet<String>, SliceError> {
    let mut keys = authored_dirty_keys(dirty, slot)?;
    // PresetBundle::project_different_keys: identity is never refreshed.
    keys.extend(
        [
            "inherits",
            "print_settings_id",
            "filament_settings_id",
            "printer_settings_id",
        ]
        .map(str::to_owned),
    );
    Ok(keys)
}

pub(super) fn bookkeeping(key: &str) -> bool {
    matches!(
        key,
        "inherits"
            | "compatible_printers"
            | "compatible_prints"
            | "compatible_printers_condition"
            | "compatible_prints_condition"
            | "print_settings_id"
            | "printer_settings_id"
    )
}

pub(crate) fn connection(key: &str) -> bool {
    matches!(
        key,
        "print_host"
            | "print_host_webui"
            | "printhost_apikey"
            | "printhost_cafile"
            | "printhost_user"
            | "printhost_password"
            | "printhost_port"
    )
}

pub(in crate::profiles) fn direct_refresh_handle(
    catalog: &crate::PresetCatalogHandle,
    raw: &ProjectSettingsRaw,
    (skip_modified_gcodes, include_filaments): (bool, bool),
) -> Result<(ProjectSettingsRaw, bool), SliceError> {
    let scope = if include_filaments {
        RefreshScope::Project(None)
    } else {
        RefreshScope::ProjectMachineProcess(None)
    };
    refresh(
        PresetLookup::CatalogHandle {
            catalog,
            skip_modified_gcodes,
        },
        raw,
        false,
        scope,
    )
}

pub(in crate::profiles) fn direct_refresh_filaments_handle(
    catalog: &crate::PresetCatalogHandle,
    raw: &ProjectSettingsRaw,
) -> Result<ProjectSettingsRaw, SliceError> {
    refresh(
        PresetLookup::CatalogHandle {
            catalog,
            skip_modified_gcodes: false,
        },
        raw,
        false,
        RefreshScope::Filaments(None),
    )
    .map(|(raw, _)| raw)
}
