use super::*;

fn template_prefix(name: &str) -> String {
    name.find(" @")
        .map_or(name, |index| &name[..index])
        .replace('/', "-")
}

fn save_clone(
    catalog_json: &str,
    kind: &str,
    source: &str,
    name: &str,
    options: (&BTreeMap<String, Value>, bool),
) -> Result<Value, SliceError> {
    let (overrides, force) = options;
    let parsed = ConfigOverrides::from_json(
        &serde_json::to_vec(overrides).map_err(|error| invalid(error.to_string()))?,
    )?;
    let bytes = preset_save_as_with_options(
        catalog_json,
        PresetRef { kind, name: source },
        name,
        &parsed,
        &PresetSaveOptions {
            overwrite: force,
            detach: true,
            ..PresetSaveOptions::default()
        },
    )?;
    serde_json::from_slice(&bytes)
        .map_err(|error| invalid(format!("generated {kind} preset is invalid JSON: {error}")))
}

pub fn create_printer_presets(
    catalog_json: &str,
    request: &CreatePrinterPresetsRequest,
) -> Result<CreatePrinterPresetsResult, SliceError> {
    let loaded = loaded_catalog(catalog_json)?;
    let plan = printer_create_plan(catalog_json, &request.input)?;
    let mut filament_failures = Vec::new();
    let mut process_failures = Vec::new();
    let mut printer_failures = Vec::new();
    let mut filament_targets = Vec::new();
    for source in &request.filament_sources {
        let prefix = template_prefix(source);
        let name = format!("{prefix} @{}", plan.printer_name);
        if loaded
            .collection(ProfileKind::Filament)?
            .find(&name)
            .is_some()
        {
            filament_failures.push(name.clone());
        }
        filament_targets.push((source.clone(), prefix, name));
    }
    let mut process_targets = Vec::new();
    for source in &request.process_sources {
        let prefix = template_prefix(source);
        let name = format!("{prefix} @{}", plan.printer_name);
        if loaded
            .collection(ProfileKind::Process)?
            .find(&name)
            .is_some()
        {
            process_failures.push(name.clone());
        }
        process_targets.push((source.clone(), prefix, name));
    }
    if loaded
        .collection(ProfileKind::Machine)?
        .find(&plan.printer_name)
        .is_some()
    {
        printer_failures.push(plan.printer_name.clone());
    }
    let force_filament = request.force_filament || request.force_rewritten;
    let force_process = request.force_process || request.force_rewritten;
    if (!filament_failures.is_empty() && !force_filament)
        || (!process_failures.is_empty() && !force_process)
        || (!printer_failures.is_empty() && !request.force_rewritten)
    {
        return Ok(CreatePrinterPresetsResult {
            presets: Vec::new(),
            filament_failures,
            process_failures,
            printer_failures,
        });
    }
    let mut presets = Vec::new();
    for (source, prefix, name) in filament_targets {
        let mut overrides = BTreeMap::new();
        overrides.insert("compatible_printers".to_owned(), json!([plan.printer_name]));
        let mut document = save_clone(
            catalog_json,
            "filament",
            &source,
            &name,
            (&overrides, force_filament),
        )?;
        let filament_id =
            filament_create_id(catalog_json, "", &prefix, || request.timestamp.clone())?;
        if let Value::Object(map) = &mut document {
            map.insert("filament_id".to_owned(), Value::String(filament_id));
        }
        presets.push(GeneratedPreset {
            kind: "filament",
            name,
            document,
        });
    }
    for (source, _prefix, name) in process_targets {
        let mut overrides = BTreeMap::new();
        overrides.insert("compatible_printers".to_owned(), json!([plan.printer_name]));
        if request.process_template {
            for (key, value) in generate_process_presets_data(plan.nozzle_diameter) {
                overrides.insert(key.to_owned(), Value::String(value));
            }
        }
        let document = save_clone(
            catalog_json,
            "process",
            &source,
            &name,
            (&overrides, force_process),
        )?;
        presets.push(GeneratedPreset {
            kind: "process",
            name,
            document,
        });
    }
    let source_config = super::super::super::preset_editor::preset_config(
        catalog_json,
        "machine",
        &request.base_printer,
    )?;
    let nozzle_count = match source_config.0.get("nozzle_diameter") {
        Some(RawConfigValue::List(values)) => values.len().max(1),
        _ => 1,
    };
    let mut overrides = BTreeMap::new();
    if request.input.create_nozzle {
        let nozzle_source = super::super::super::preset_editor::preset_config(
            catalog_json,
            "machine",
            &request.input.source_printer,
        )?;
        for key in [
            "printable_area",
            "printable_height",
            "bed_custom_model",
            "bed_custom_texture",
        ] {
            if let Some(value) = nozzle_source.0.get(key) {
                overrides.insert(
                    key.to_owned(),
                    serde_json::to_value(value).map_err(|error| invalid(error.to_string()))?,
                );
            }
        }
    }
    overrides.insert(
        "printer_model".to_owned(),
        Value::String(plan.model_name.clone()),
    );
    overrides.insert(
        "printer_variant".to_owned(),
        Value::String(plan.nozzle.clone()),
    );
    overrides.insert(
        "nozzle_diameter".to_owned(),
        Value::Array(vec![Value::String(plan.nozzle.clone()); nozzle_count]),
    );
    if let Some(area) = &plan.printable_area {
        overrides.insert("printable_area".to_owned(), json!(area));
        overrides.insert(
            "printable_height".to_owned(),
            Value::String(format_number(plan.printable_height.unwrap_or_default())),
        );
        overrides.insert(
            "bed_custom_model".to_owned(),
            Value::String(request.input.bed_custom_model.clone()),
        );
        overrides.insert(
            "bed_custom_texture".to_owned(),
            Value::String(request.input.bed_custom_texture.clone()),
        );
    }
    let document = save_clone(
        catalog_json,
        "machine",
        &request.base_printer,
        &plan.printer_name,
        (&overrides, request.force_rewritten),
    )?;
    presets.push(GeneratedPreset {
        kind: "machine",
        name: plan.printer_name.clone(),
        document,
    });
    Ok(CreatePrinterPresetsResult {
        presets,
        filament_failures: Vec::new(),
        process_failures: Vec::new(),
        printer_failures: Vec::new(),
    })
}
