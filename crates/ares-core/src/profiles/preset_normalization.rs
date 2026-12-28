use std::sync::LazyLock;

use crate::project::raw_settings::{ProjectSettingsRaw, RawConfigValue};

use serde::Deserialize;
use serde_json::Value;

use crate::{
    ProfileKind, SliceError, SliceOptions,
    options::{OrcaBool, json_deserialize, registry},
};

static VARIANT_KEYS: LazyLock<Box<[&'static str]>> = LazyLock::new(|| {
    let mut keys: Vec<&'static str> = registry::print_options_with_variant()
        .iter()
        .chain(registry::filament_options_with_variant())
        .chain(registry::printer_options_with_variant_1())
        .chain(registry::printer_options_with_variant_2())
        .copied()
        .collect();
    keys.sort_unstable();
    keys.dedup();
    keys.into_boxed_slice()
});

static VARIANT_KEY_SET: LazyLock<std::collections::HashSet<&'static str>> =
    LazyLock::new(|| VARIANT_KEYS.iter().copied().collect());

fn is_variant_key(key: &str) -> bool {
    VARIANT_KEY_SET.contains(key)
}

// Preset.cpp:338-350: replace a whole nil vector against the unchanged parent/default
// before overlay; extend_default_config_length then resizes the completed layer.
pub(super) fn replace_nil_from_defaults(
    authored: &mut ProjectSettingsRaw,
    defaults: &ProjectSettingsRaw,
) -> Result<(), SliceError> {
    let mut candidates = ProjectSettingsRaw::default();
    candidates.extend(
        authored
            .entries()
            .filter(|(key, _)| {
                is_variant_key(key)
                    && registry::option_metadata(key).is_some_and(|metadata| metadata.nullable)
                    && !super::project_refresh::keys::is_filament_extruder_override_key(key)
                    && defaults.get(key).is_some()
            })
            .map(|(key, value)| (key.clone(), value.clone())),
    );
    if candidates.as_map().is_empty() {
        return Ok(());
    }
    let options =
        json_deserialize::deserialize_preset_config::<SliceOptions>(candidates.into_object())
            .map_err(SliceError::InvalidInput)?;
    let mut replacements = Vec::new();
    for (key, value) in options.values() {
        let Value::Array(values) = value else {
            unreachable!("nullable preset variant options are vectors")
        };
        if values.iter().all(|value| value == "nil")
            && let Some(default) = defaults.get(key)
        {
            replacements.push((key.clone(), default.clone()));
        }
    }
    authored.extend(replacements);
    Ok(())
}

// Preset.cpp:301-357: extended_preset_variants only reads variant and length keys.
#[derive(Clone, Copy)]
enum VariantSlot {
    Process,
    Filament,
    Machine,
    MachineTwo,
}

static VARIANT_SLOTS: LazyLock<std::collections::HashMap<&'static str, VariantSlot>> =
    LazyLock::new(|| {
        let mut slots = std::collections::HashMap::new();
        for key in registry::print_options_with_variant() {
            slots.entry(*key).or_insert(VariantSlot::Process);
        }
        for key in registry::filament_options_with_variant() {
            slots.entry(*key).or_insert(VariantSlot::Filament);
        }
        for key in registry::printer_options_with_variant_1() {
            slots.entry(*key).or_insert(VariantSlot::Machine);
        }
        for key in registry::printer_options_with_variant_2() {
            slots.entry(*key).or_insert(VariantSlot::MachineTwo);
        }
        slots
    });

fn list_length(raw: &ProjectSettingsRaw, key: &str, default: usize) -> usize {
    match raw.get(key) {
        Some(RawConfigValue::List(items)) => items.len(),
        _ => default,
    }
}

pub(super) fn extend_default_config_length(raw: &mut ProjectSettingsRaw) -> Result<(), SliceError> {
    let process = list_length(raw, "print_extruder_variant", 1);
    let filament = list_length(raw, "filament_extruder_variant", 1);
    let machine = list_length(
        raw,
        "printer_extruder_variant",
        list_length(raw, "nozzle_diameter", 1),
    );
    let mut updates = Vec::new();
    for (key, value) in raw.entries() {
        let Some(slot) = VARIANT_SLOTS.get(key.as_str()) else {
            continue;
        };
        let size = match slot {
            VariantSlot::Process => process,
            VariantSlot::Filament => filament,
            VariantSlot::Machine => machine,
            VariantSlot::MachineTwo => machine * 2,
        };
        let RawConfigValue::List(values) = value else {
            continue;
        };
        if values.len() == size {
            continue;
        }
        let mut values = values.clone();
        let fill = match values.first() {
            Some(first) => first.clone(),
            None => {
                let json = crate::options::vector_resize::default_array_member(key)?;
                serde_json::from_value(json).map_err(|error| {
                    SliceError::InvalidInput(format!("invalid variant default for {key}: {error}"))
                })?
            }
        };
        if size <= values.len() {
            values.truncate(size);
        } else {
            values.resize(size, fill);
        }
        updates.push((key.clone(), values));
    }
    for (key, values) in updates {
        raw.insert(key, RawConfigValue::List(values));
    }
    Ok(())
}

pub(super) fn complete_process_variants(raw: &mut ProjectSettingsRaw) -> Result<(), SliceError> {
    let mut process = ProjectSettingsRaw::default();
    process.extend(
        raw.entries()
            .filter(|(key, _)| registry::print_options_with_variant().contains(&key.as_str()))
            .map(|(key, value)| (key.clone(), value.clone())),
    );
    extend_default_config_length(&mut process)?;
    raw.extend_raw(&process);
    Ok(())
}

// Preset.cpp:375-389 pads inherited vectors; roots use the full extension at1944.
pub(super) fn complete_machine_variants(
    raw: &mut ProjectSettingsRaw,
    inherited: bool,
) -> Result<(), SliceError> {
    let mut printer = ProjectSettingsRaw::default();
    printer.extend(
        raw.entries()
            .filter(|(key, _)| {
                key.as_str() == "nozzle_diameter"
                    || registry::printer_options_with_variant_1().contains(&key.as_str())
                    || registry::printer_options_with_variant_2().contains(&key.as_str())
            })
            .map(|(key, value)| (key.clone(), value.clone())),
    );
    let options =
        json_deserialize::deserialize_preset_config::<SliceOptions>(printer.into_object())
            .map_err(SliceError::InvalidInput)?;
    if inherited
        && options
            .values()
            .get("printer_extruder_variant")
            .and_then(Value::as_array)
            .is_none_or(Vec::is_empty)
    {
        return Ok(());
    }
    for (key, value) in options.extended_preset_variants()? {
        let source = options.values()[&key].as_array().unwrap();
        let target = value.as_array().unwrap();
        if !inherited || (!source.is_empty() && target.len() > source.len()) {
            raw.insert(key, serde_json::from_value(value).unwrap());
        }
    }
    Ok(())
}

// Preset.cpp:535-541 runs once on the completed machine preset, not each parent.
pub(super) fn normalize_machine(raw: &mut ProjectSettingsRaw) -> Result<bool, SliceError> {
    let mut input = ProjectSettingsRaw::default();
    input.extend(
        raw.entries()
            .filter(|(key, _)| {
                matches!(
                    key.as_str(),
                    "single_extruder_multi_material"
                        | "extruder_variant_list"
                        | "printer_extruder_id"
                        | "printer_extruder_variant"
                        | "print_extruder_variant"
                        | "filament_extruder_variant"
                ) || registry::extruder_option_keys().contains(&key.as_str())
                    || registry::printer_options_with_variant_2().contains(&key.as_str())
            })
            .map(|(key, value)| (key.clone(), value.clone())),
    );
    let mut options =
        json_deserialize::deserialize_preset_config::<SliceOptions>(input.into_object())
            .map_err(SliceError::InvalidInput)?;
    let Some(single_material) = options.values().get("single_extruder_multi_material") else {
        return Ok(false);
    };
    if OrcaBool::deserialize(single_material.clone())
        .map_err(|error| SliceError::InvalidInput(error.to_string()))?
        .0
    {
        return Ok(false);
    }
    let Some(Value::Array(nozzles)) = options.values().get("nozzle_diameter") else {
        return Ok(false);
    };
    options.set_num_extruders(nozzles.len())?;
    for key in [
        "extruder_variant_list",
        "printer_extruder_id",
        "printer_extruder_variant",
    ]
    .into_iter()
    .chain(registry::extruder_option_keys().iter().copied())
    .chain(registry::printer_options_with_variant_2().iter().copied())
    .filter(|key| *key != "default_filament_profile")
    {
        if let Some(value) = options.values().get(key) {
            raw.insert(
                key.to_owned(),
                serde_json::from_value(value.clone()).unwrap(),
            );
        }
    }
    Ok(true)
}

// Preset::normalize (Preset.cpp:555-599) on each preset PresetCollection::load_presets loads (:1947).
pub(super) fn normalize(raw: &mut ProjectSettingsRaw, kind: ProfileKind) -> Result<(), SliceError> {
    match kind {
        ProfileKind::Machine => normalize_machine(raw).map(drop),
        ProfileKind::Filament => normalize_filament(raw),
        ProfileKind::Process => Ok(()),
    }
}

static FILAMENT_NORMALIZE_KEYS: LazyLock<Vec<&'static str>> = LazyLock::new(|| {
    super::project_refresh::keys::names(ProfileKind::Filament)
        .filter(|key| {
            !matches!(*key, "compatible_prints" | "compatible_printers")
                && !registry::filament_options_with_variant().contains(key)
                && !super::project_refresh::dev_key(key)
                && crate::option_definition(key)
                    .is_some_and(|definition| super::project_refresh::is_vector(definition.kind))
        })
        .collect()
});

// Preset.cpp:576-598: a loaded filament preset keeps one value per filament (its
// `filament_diameter` count) in every filament vector but the variant, dev and compatibility ones.
fn normalize_filament(raw: &mut ProjectSettingsRaw) -> Result<(), SliceError> {
    let Some(size) = raw.get("filament_diameter").map(RawConfigValue::len) else {
        return Ok(());
    };
    for &key in FILAMENT_NORMALIZE_KEYS.iter() {
        let Some(RawConfigValue::List(values)) = raw.get(key) else {
            continue;
        };
        if values.len() == size {
            continue;
        }
        let mut values = values.clone();
        // Config.hpp:687-716: extend with the vector's own first value, or the default's.
        let fill = match values.first() {
            Some(first) => first.clone(),
            None => match super::project_refresh::keys::default_value(key)? {
                Some(RawConfigValue::List(defaults)) => defaults[0].clone(),
                default => unreachable!("{key} has a vector default: {default:?}"),
            },
        };
        values.resize(size, fill);
        raw.insert(key.to_owned(), RawConfigValue::List(values));
    }
    if let Some(RawConfigValue::List(names)) = raw.get("filament_settings_id") {
        let mut names = names.clone();
        names.resize(size, RawConfigValue::Text(String::new()));
        raw.insert(
            "filament_settings_id".to_owned(),
            RawConfigValue::List(names),
        );
    }
    Ok(())
}
