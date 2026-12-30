use super::{LoadSettingsRequest, ensure_machine_printer_model, invalid, parse_file};
use crate::{
    OptionValueKind, ProfileKind, SliceError,
    options::json_deserialize,
    profiles::{
        catalog::{Catalog, LoadedPresetSources, ProfileDocument},
        project_selection::cli_different_settings,
    },
    project::raw_settings::{ProjectSettingsRaw, RawConfigValue},
};

/// Extracts the adjudication inputs of the `--load-settings` file loop
/// (`OrcaSlicer.cpp:2034-2098`): the first machine and process
/// descriptors, and the supplied machine's own options for direct STL.
/// Reuses `parse_file` so per-file validation errors are identical to
/// `compose_load_settings`; duplicate-kind lists surface the same
/// duplicate error (`:2035-2038,:2074-2078`).
pub(super) fn load_settings_preset_names(
    request: &LoadSettingsRequest<'_>,
    catalog: &Catalog,
    direct_stl: bool,
) -> Result<crate::project_slice::compatibility::LoadedPresetNames, SliceError> {
    use crate::project_slice::compatibility::LoadedPresetNames;
    let mut machine = None;
    let mut machine_file_present = false;
    let mut printer_model = String::new();
    let mut process = None;
    let mut process_file_present = false;
    let mut direct_stl_machine = None;
    let mut machine_different = None;
    let mut machine_listed = None;
    let mut machine_default_bed_type = None;
    let mut process_sets_bed_type = false;
    let mut process_different = None;
    let mut process_listed = None;
    for file in request.settings {
        let (kind, document) = parse_file(file, request.loaded_sources)?;
        let (mut document, parent) = catalog.admit_document(
            ProfileKind::parse(&kind)?,
            document,
            file.label,
            file.source_identity,
        )?;
        match kind.as_str() {
            "machine" => {
                if machine.is_some() {
                    return Err(SliceError::InvalidPresetFile(
                        crate::PresetFileFailure::Message(format!(
                            "duplicate machine config file: {}",
                            file.label
                        )),
                    ));
                }
                machine_file_present = true;
                ensure_machine_printer_model(&mut document);
                if let Some(RawConfigValue::Text(model)) = document.fields.get("printer_model") {
                    printer_model = model.clone();
                }
                if document.name.is_empty() {
                    continue;
                }
                machine_different = parent
                    .map(|parent| cli_different_settings(&document.fields, parent))
                    .transpose()?;
                machine_listed = listed_different_settings(&document.fields)?;
                machine = Some(descriptor(&document));
                machine_default_bed_type =
                    Some(default_bed_type(request.loaded_sources, &document));
                if direct_stl {
                    let mut raw = ProjectSettingsRaw::default();
                    raw.extend(document.fields);
                    raw.insert(
                        "printer_settings_id".to_owned(),
                        RawConfigValue::Text(document.name),
                    );
                    direct_stl_machine = Some(raw);
                }
            }
            "process" => {
                if process.is_some() {
                    return Err(SliceError::InvalidPresetFile(
                        crate::PresetFileFailure::Message(format!(
                            "duplicate process config file: {}",
                            file.label
                        )),
                    ));
                }
                process_file_present = true;
                if document.name.is_empty() {
                    continue;
                }
                let mut preset = descriptor(&document);
                if direct_stl
                    && matches!(document.fields.get("compatible_printers"), Some(RawConfigValue::Text(s)) if s.is_empty())
                {
                    preset.compatible_printers.clear();
                }
                process = Some(preset);
                process_listed = listed_different_settings(&document.fields)?;
                process_sets_bed_type = document.fields.contains_key("curr_bed_type")
                    || parent.is_some_and(|parent| parent.contains_key("curr_bed_type"));
                process_different = parent
                    .map(|parent| cli_different_settings(&document.fields, parent))
                    .transpose()?;
            }
            _ => {}
        }
    }
    Ok(LoadedPresetNames {
        machine,
        machine_file_present,
        printer_model,
        machine_different,
        machine_listed,
        process,
        process_file_present,
        process_different,
        process_listed,
        embedded: None,
        direct_stl_machine,
        machine_default_bed_type,
        process_sets_bed_type,
        filament_indices: Vec::new(),
        filament_different: Vec::new(),
        loaded_filament_names: Vec::new(),
    })
}

/// `OrcaSlicer.cpp:3382-3389`: the bundle's own printer of that name answers, else the supplied file.
fn default_bed_type(
    sources: Option<&LoadedPresetSources>,
    document: &ProfileDocument,
) -> crate::ProjectBedType {
    let preset = sources.and_then(|sources| sources.printer_preset(&document.name));
    let token = |key: &str| {
        preset
            .as_ref()
            .map_or_else(|| document.fields.get(key), |fields| fields.get(key))
            .and_then(RawConfigValue::token)
            .unwrap_or_default()
    };
    let printer_model = token("printer_model");
    let model_id = sources.map_or_else(String::new, |sources| {
        if sources.has_data_bundle() {
            sources.model_id_for_printer_model(&printer_model)
        } else {
            sources.builtin_model_id_for_printer_model(&printer_model)
        }
    });
    crate::DefaultBedType(token("default_bed_type")).resolve(&model_id)
}

fn listed_different_settings(
    fields: &std::collections::BTreeMap<String, RawConfigValue>,
) -> Result<Option<Vec<String>>, SliceError> {
    let value = fields
        .get("different_settings_to_system")
        .map(|value| match value {
            RawConfigValue::Text(wire) => {
                json_deserialize::decode(OptionValueKind::Strings, wire).map_err(invalid)
            }
            value => Ok(value.clone()),
        })
        .transpose()?;
    Ok(value.map(|value| {
        (0..value.len())
            .filter_map(|index| value.element(index)?.token())
            .collect()
    }))
}

pub(super) fn descriptor(
    document: &ProfileDocument,
) -> crate::project_slice::compatibility::PresetDescriptor {
    crate::project_slice::compatibility::PresetDescriptor {
        name: document.name.clone(),
        from: document
            .fields
            .get("from")
            .and_then(|value| value.token())
            .unwrap_or_default(),
        inherits: document.inherits.clone(),
        compatible_printers: document
            .fields
            .get("compatible_printers")
            .map(|value| match value {
                RawConfigValue::List(values) => values
                    .iter()
                    .map(|item| match item {
                        RawConfigValue::Text(text) => text.clone(),
                        _ => String::new(),
                    })
                    .collect(),
                RawConfigValue::Text(text) => {
                    match json_deserialize::decode(OptionValueKind::Strings, text) {
                        Ok(RawConfigValue::List(values)) => {
                            values.into_iter().filter_map(|item| item.token()).collect()
                        }
                        _ => vec![text.clone()],
                    }
                }
                _ => Vec::new(),
            })
            .unwrap_or_default(),
        compatible_printers_condition: match document.fields.get("compatible_printers_condition") {
            Some(RawConfigValue::Text(condition)) => condition.clone(),
            _ => String::new(),
        },
    }
}
