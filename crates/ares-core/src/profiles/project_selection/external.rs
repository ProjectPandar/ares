use super::{
    super::project_refresh::preset::{dirty_keys, strings},
    LoadedCatalog, PresetConfig, collection,
};
use crate::{
    ProfileKind, SliceError,
    project::raw_settings::{ProjectSettingsRaw, RawConfigValue},
};

pub(super) struct ExternalFilamentArgs<'a> {
    pub(super) filament_collection: &'a collection::Collection,
    pub(super) source: &'a ProjectSettingsRaw,
    pub(super) filament_ids: &'a [String],
    pub(super) inherited: &'a [String],
    pub(super) machine_conditions: &'a [String],
    pub(super) process_conditions: &'a [String],
    pub(super) differences: &'a [String],
    pub(super) filament_count: usize,
    pub(super) filename: &'a str,
    pub(super) version: &'a str,
    pub(super) splitter: &'a crate::profiles::project_refresh::FilamentDevValueSplitter,
}

struct FilamentValueContext<'a> {
    source: &'a ProjectSettingsRaw,
    splitter: &'a crate::profiles::project_refresh::FilamentDevValueSplitter,
    filament: usize,
    process_multi_extruder: bool,
    variant_keys: &'a [&'a str],
    variant_indices: &'a [usize],
    extruder_variant_count: usize,
}

fn filament_value(
    (key, values): (&str, RawConfigValue),
    context: FilamentValueContext<'_>,
) -> Result<Option<RawConfigValue>, SliceError> {
    if crate::profiles::is_filament_dev_key(key) {
        return Ok(context
            .splitter
            .slot_value(context.source, key, context.filament)?
            .map(RawConfigValue::List));
    }
    let RawConfigValue::List(values) = values else {
        return Ok(Some(values));
    };
    if context.process_multi_extruder
        && (key == "filament_extruder_variant" || context.variant_keys.contains(&key))
    {
        let mut values = values;
        let fallback = first_variant_value(&values)?;
        values.resize(context.extruder_variant_count, fallback);
        let start = context.variant_indices[context.filament];
        let end = context
            .variant_indices
            .get(context.filament + 1)
            .copied()
            .unwrap_or(context.extruder_variant_count);
        return Ok(Some(RawConfigValue::List(variant_range(
            &values, start, end,
        )?)));
    }
    // ConfigOptionVector::get_at (Config.hpp:676-680).
    Ok(Some(RawConfigValue::List(
        values
            .get(context.filament)
            .or(values.first())
            .cloned()
            .map_or_else(Vec::new, |value| vec![value]),
    )))
}

pub(super) fn load_external_filaments(
    ExternalFilamentArgs {
        filament_collection,
        source,
        filament_ids,
        inherited,
        machine_conditions,
        process_conditions,
        differences,
        filament_count,
        filename,
        version,
        splitter,
    }: ExternalFilamentArgs<'_>,
) -> Result<Vec<collection::PresetCollectionState>, SliceError> {
    let extruder_variant_count = strings(source, "filament_extruder_variant").len();
    let mut self_indices = strings(source, "filament_self_index")
        .into_iter()
        .map(|value| value.parse::<usize>().unwrap_or_default())
        .collect::<Vec<_>>();
    if self_indices.len() < filament_count {
        self_indices.resize(filament_count, 0);
        for (index, value) in self_indices.iter_mut().enumerate() {
            *value = index + 1;
        }
    }
    if source.contains_key("extruder_variant_list")
        && (extruder_variant_count != self_indices.len() || extruder_variant_count < filament_count)
    {
        return Err(SliceError::InvalidInput(
            "invalid configuration file: filament variant and self-index counts differ".to_owned(),
        ));
    }
    let process_multi_extruder =
        source.contains_key("extruder_variant_list") && filament_count != extruder_variant_count;
    let mut variant_indices = vec![0; filament_count];
    if process_multi_extruder {
        let mut cur_filament_id = 1;
        for (index, self_index) in self_indices.iter().enumerate() {
            if cur_filament_id > filament_count {
                break;
            }
            if *self_index != cur_filament_id {
                continue;
            }
            variant_indices[cur_filament_id - 1] = index;
            cur_filament_id += 1;
        }
    }
    let variant_keys = crate::options::registry::filament_options_with_variant();
    let defaults = PresetConfig::defaults(ProfileKind::Filament)?.0;
    let mut configs = Vec::with_capacity(filament_count);
    for filament in 0..filament_count {
        let mut config = PresetConfig(defaults.clone());
        for (key, _default) in defaults.entries() {
            let Some(value) = super::config::project_value(source, key)? else {
                continue;
            };
            let RawConfigValue::List(values) = value.as_ref() else {
                config.0.insert(key.clone(), value.into_owned());
                continue;
            };
            if matches!(key.as_str(), "compatible_printers" | "compatible_prints") {
                continue;
            }
            let Some(values) = filament_value(
                (key.as_str(), RawConfigValue::List(values.clone())),
                FilamentValueContext {
                    source,
                    splitter,
                    filament,
                    process_multi_extruder,
                    variant_keys,
                    variant_indices: &variant_indices,
                    extruder_variant_count,
                },
            )?
            else {
                continue;
            };
            config.0.insert(key.clone(), values);
        }
        config.set_string(
            "compatible_printers_condition",
            machine_conditions
                .get(filament + 1)
                .cloned()
                .unwrap_or_default(),
        );
        config.set_string(
            "compatible_prints_condition",
            process_conditions
                .get(filament)
                .cloned()
                .unwrap_or_default(),
        );
        let mut parent = inherited.get(filament + 1).cloned().unwrap_or_default();
        if !parent.is_empty()
            && let Some(converted) = converted_filament_preset_name(source, &parent)
        {
            parent = converted.to_owned();
        }
        config.set_string("inherits", parent.clone());
        config.set_string(
            "different_settings_to_system",
            differences.get(filament + 1).cloned().unwrap_or_default(),
        );
        let mut name = strings(source, "filament_settings_id")
            .get(filament)
            .cloned()
            .unwrap_or_default();
        if parent.is_empty()
            && let Some(converted) = converted_filament_preset_name(source, &name)
        {
            name = converted.to_owned();
        }
        config.set_string("filament_settings_id", name);
        config.set_string(
            "filament_self_index",
            self_indices
                .get(variant_indices[filament])
                .copied()
                .unwrap_or(filament + 1)
                .to_string(),
        );
        configs.push(config);
    }

    let mut collection = filament_collection.clone();
    let mut states = Vec::with_capacity(filament_count);
    for filament in (0..filament_count).rev() {
        let mut protected = dirty_keys(differences, filament + 1)?;
        protected.extend(
            [
                "inherits",
                "print_settings_id",
                "filament_settings_id",
                "printer_settings_id",
            ]
            .map(str::to_owned),
        );
        let (config, _) = collection.materialize(&configs[filament].0, &protected)?;
        let select = if filament == 0 {
            collection::LoadAndSelect::Always
        } else {
            collection::LoadAndSelect::OnlyIfModified
        };
        let state = collection.select_without_records(collection::SelectionArgs {
            config,
            filename,
            project_version: version,
            filament_id: filament_ids.get(filament).map(String::as_str).unwrap_or(""),
            select,
            preserve_compatible: true,
        })?;
        states.push(state);
    }
    let shared = std::sync::Arc::clone(&collection.records);
    for state in &mut states {
        state.records = std::sync::Arc::clone(&shared);
    }
    states.reverse();
    Ok(states)
}

fn first_variant_value(values: &[RawConfigValue]) -> Result<RawConfigValue, SliceError> {
    values.first().cloned().ok_or_else(|| {
        SliceError::InvalidInput("invalid configuration file: empty variant vector".to_owned())
    })
}

// PresetBundle.cpp:6349–6353: convert either the saved name or its parent before lookup.
pub(super) fn convert_single_filament_preset_name(
    source: &ProjectSettingsRaw,
    combined: &mut ProjectSettingsRaw,
    parent: &str,
) {
    if parent.is_empty() {
        let mut names = strings(source, "filament_settings_id");
        if let Some(name) = names.first_mut()
            && let Some(converted) = converted_filament_preset_name(source, name)
        {
            *name = converted.to_owned();
            combined.insert_strings("filament_settings_id", &names);
        }
    } else if let Some(converted) = converted_filament_preset_name(source, parent) {
        combined.insert(
            "inherits".to_owned(),
            RawConfigValue::Text(converted.to_owned()),
        );
    }
}

fn converted_filament_preset_name(source: &ProjectSettingsRaw, name: &str) -> Option<&'static str> {
    let machine = strings(source, "printer_settings_id")
        .into_iter()
        .next()
        .unwrap_or_default();
    filament_name_conversion(&machine, name)
}

pub(in crate::profiles) fn filament_name_conversion(
    machine: &str,
    name: &str,
) -> Option<&'static str> {
    match machine {
        "Bambu Lab H2D 0.6 nozzle" => match name {
            "Bambu PLA Basic @BBL H2D" => Some("Bambu PLA Basic @BBL H2D 0.6 nozzle"),
            "Bambu PLA Matte @BBL H2D" => Some("Bambu PLA Matte @BBL H2D 0.6 nozzle"),
            "Bambu ABS @BBL H2D" => Some("Bambu ABS @BBL H2D 0.6 nozzle"),
            _ => None,
        },
        "Bambu Lab H2D 0.8 nozzle" => match name {
            "Bambu PETG HF @BBL H2D 0.6 nozzle" => Some("Bambu PETG HF @BBL H2D 0.8 nozzle"),
            "Bambu ASA @BBL H2D 0.6 nozzle" => Some("Bambu ASA @BBL H2D 0.8 nozzle"),
            _ => None,
        },
        _ => None,
    }
}

fn variant_range(
    values: &[RawConfigValue],
    start: usize,
    end: usize,
) -> Result<Vec<RawConfigValue>, SliceError> {
    if start > end {
        return Err(SliceError::InvalidInput(
            "invalid configuration file: filament_self_index does not order filament_extruder_variant entries"
                .to_owned(),
        ));
    }
    Ok(values[start..end].to_vec())
}

/// Local preset configs of the project's filament slots (`filament_settings_id`, else the
/// inherited parent), used to guess missing per-filament device option counts.
pub(super) fn filament_slot_presets<'a>(
    catalog: &'a LoadedCatalog,
    source: &ProjectSettingsRaw,
    inherited: &[String],
    count: usize,
) -> Result<Vec<Option<&'a ProjectSettingsRaw>>, SliceError> {
    let collection = catalog.collection(ProfileKind::Filament)?;
    let names = strings(source, "filament_settings_id");
    Ok((0..count)
        .map(|slot| {
            let name = names.get(slot).map(String::as_str).unwrap_or("");
            let parent = inherited.get(slot + 1).map(String::as_str).unwrap_or("");
            collection
                .find(name)
                .or_else(|| collection.find(parent))
                .map(|position| &collection.records[position].config.0)
        })
        .collect())
}
