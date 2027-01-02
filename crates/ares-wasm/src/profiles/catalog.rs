mod dialogs;
mod methods;

use wasm_bindgen::prelude::*;

/// Stateful preset catalog (`PresetBundle` holding semantics): vendor data is
/// parsed once per `addVendor` / `fromJson` and reused across filtering,
/// profile slicing, and plater session operations without duplicating vendor JSON.
#[wasm_bindgen]
pub struct PresetCatalog {
    pub(crate) handle: ares_core::PresetCatalogHandle,
    json: methods::CatalogJson,
}

impl Default for PresetCatalog {
    fn default() -> Self {
        Self::new()
    }
}

#[wasm_bindgen]
impl PresetCatalog {
    #[wasm_bindgen(constructor)]
    pub fn new() -> Self {
        Self {
            handle: ares_core::PresetCatalogHandle::new(),
            json: methods::CatalogJson::new(),
        }
    }

    /// Parses one `{vendors, imports}` JSON string into a reusable handle.
    #[wasm_bindgen(js_name = fromJson)]
    pub fn from_json(catalog_json: String) -> Result<PresetCatalog, JsValue> {
        Self::from_json_str(catalog_json).map_err(|error| JsValue::from_str(&error))
    }

    /// The catalog's `{vendors, imports}` JSON, e.g. to open the same catalog in a helper engine.
    #[wasm_bindgen(js_name = catalogJson)]
    pub fn catalog_json_string(&self) -> String {
        self.catalog_json().to_owned()
    }

    /// Loads and pads this catalog's presets once (`PresetBundle::load_presets`),
    /// so later profile and project loads reuse them without copying JSON across WASM.
    #[wasm_bindgen(js_name = loadPresetBundle)]
    pub fn load_preset_bundle(&self) -> Result<(), JsValue> {
        self.load_preset_bundle_json()
            .map_err(|error| JsValue::from_str(&error))
    }

    /// One vendor envelope `{id, index, files}` (Uint8Array JSON bytes).
    #[wasm_bindgen(js_name = addVendor)]
    pub fn add_vendor(&mut self, vendor_json: Vec<u8>) -> Result<(), JsValue> {
        self.add_vendor_json(&vendor_json)
            .map_err(|error| JsValue::from_str(&error))
    }

    /// An Orca preset JSON or `.orca_*`/`.zip` import.
    #[wasm_bindgen(js_name = addImport)]
    pub fn add_import(&mut self, input: Vec<u8>, filename: String) -> Result<(), JsValue> {
        self.add_import_json(&input, &filename)
            .map_err(|error| JsValue::from_str(&error))
    }

    #[wasm_bindgen(js_name = filterCompatible)]
    pub fn filter_compatible(
        &self,
        printer: String,
        process: Option<String>,
    ) -> Result<String, JsValue> {
        self.filter_compatible_json(&printer, process.as_deref())
            .map_err(|error| JsValue::from_str(&error))
    }

    /// Selectable printers grouped by vendor, as JSON
    /// `[{vendor, name, printer_model, printer_variant}]`.
    #[wasm_bindgen(js_name = printers)]
    pub fn printers(&self) -> Result<String, JsValue> {
        self.printers_json()
            .map_err(|error| JsValue::from_str(&error))
    }

    /// System printer models in "System presets" group order, as JSON
    /// `[{model}]` (`PresetComboBoxes.cpp:1243-1251, 1427`).
    #[wasm_bindgen(js_name = printerModels)]
    pub fn printer_models(&self) -> Result<String, JsValue> {
        self.printer_models_json()
            .map_err(|error| JsValue::from_str(&error))
    }

    /// `PresetBundle::get_similar_printer_preset`: resolves a model/variant
    /// pair to a concrete preset name (JSON string or null), given the
    /// selected printer's name and `printer_variant`.
    #[wasm_bindgen(js_name = similarPrinterPreset)]
    pub fn similar_printer_preset(
        &self,
        model: String,
        variant: String,
        current_name: String,
        current_variant: String,
    ) -> String {
        self.similar_printer_preset_json(&model, &variant, &current_name, &current_variant)
    }

    /// `PresetBundle::printer_preset_variant`: the variant a printer preset stands for,
    /// as a JSON string or null.
    #[wasm_bindgen(js_name = printerPresetVariant)]
    pub fn printer_preset_variant(&self, name: String) -> String {
        self.printer_preset_variant_json(&name)
    }

    /// `PresetBundle::get_printer_preset_of_variant`: the preset a nozzle pick switches
    /// to, as a JSON string or null.
    #[wasm_bindgen(js_name = printerPresetOfVariant)]
    pub fn printer_preset_of_variant(
        &self,
        variant: String,
        current_name: String,
        current_variant: String,
    ) -> String {
        self.printer_preset_of_variant_json(&variant, &current_name, &current_variant)
    }

    /// Resolved values (after `inherits`) of the named presets of `kind`
    /// ("machine" | "process" | "filament"), as JSON `[{key: value}]` in
    /// `names` order; `names_json` and `keys_json` are JSON string arrays.
    #[wasm_bindgen(js_name = presetValues)]
    pub fn preset_values(
        &self,
        kind: String,
        names_json: String,
        keys_json: String,
    ) -> Result<String, JsValue> {
        self.preset_values_json(&kind, &names_json, &keys_json)
            .map_err(|error| JsValue::from_str(&error))
    }

    #[wasm_bindgen(js_name = filamentCreateChoices)]
    pub fn filament_create_choices(
        &self,
        filament_type: &str,
        installed_json: &str,
    ) -> Result<String, JsValue> {
        let installed: Vec<String> = serde_json::from_str(installed_json)
            .map_err(|error| JsValue::from_str(&error.to_string()))?;
        let choices =
            ares_core::filament_create_choices(self.catalog_json(), filament_type, &installed)
                .map_err(|error| JsValue::from_str(&error.to_string()))?;
        serde_json::to_string(&choices).map_err(|error| JsValue::from_str(&error.to_string()))
    }

    #[wasm_bindgen(js_name = filamentCreatePlan)]
    pub fn filament_create_plan(&self, input_json: &str) -> Result<String, JsValue> {
        let input: ares_core::FilamentCreateInput = serde_json::from_str(input_json)
            .map_err(|error| JsValue::from_str(&error.to_string()))?;
        let plan = ares_core::filament_create_plan(self.catalog_json(), &input)
            .map_err(|error| JsValue::from_str(&error.to_string()))?;
        serde_json::to_string(&plan).map_err(|error| JsValue::from_str(&error.to_string()))
    }

    #[wasm_bindgen(js_name = filamentCreateId)]
    pub fn filament_create_id(
        &self,
        preset_name: &str,
        table_json: &str,
        timestamp: Option<String>,
    ) -> Result<Option<String>, JsValue> {
        ares_core::filament_create_id_step(
            self.catalog_json(),
            table_json,
            preset_name,
            timestamp.as_deref(),
        )
        .map_err(|error| JsValue::from_str(&error.to_string()))
    }

    #[wasm_bindgen(js_name = cloneFilamentPresets)]
    pub fn clone_filament_presets(&self, request_json: &str) -> Result<String, JsValue> {
        let request: ares_core::CloneFilamentPresetsRequest = serde_json::from_str(request_json)
            .map_err(|error| JsValue::from_str(&error.to_string()))?;
        let result = ares_core::clone_presets_for_filament(self.catalog_json(), &request)
            .map_err(|error| JsValue::from_str(&error.to_string()))?;
        serde_json::to_string(&result).map_err(|error| JsValue::from_str(&error.to_string()))
    }

    #[wasm_bindgen(js_name = printerCreateOptions)]
    pub fn printer_create_options(&self) -> Result<String, JsValue> {
        let options = ares_core::printer_create_options();
        serde_json::to_string(&options).map_err(|error| JsValue::from_str(&error.to_string()))
    }

    #[wasm_bindgen(js_name = printerCreateChoices)]
    pub fn printer_create_choices(&self) -> Result<String, JsValue> {
        let choices = ares_core::printer_create_choices(self.catalog_json())
            .map_err(|error| JsValue::from_str(&error.to_string()))?;
        serde_json::to_string(&choices).map_err(|error| JsValue::from_str(&error.to_string()))
    }

    #[wasm_bindgen(js_name = printerPage2Choices)]
    pub fn printer_page2_choices(
        &self,
        vendor: Option<String>,
        selected_printer: Option<String>,
        nozzle: f64,
    ) -> Result<String, JsValue> {
        let choices = self
            .handle
            .printer_page2_choices(
                vendor.as_deref(),
                selected_printer.as_deref(),
                nozzle as f32,
            )
            .map_err(|error| JsValue::from_str(&error.to_string()))?;
        serde_json::to_string(&choices).map_err(|error| JsValue::from_str(&error.to_string()))
    }

    #[wasm_bindgen(js_name = printerPage2Presets)]
    pub fn printer_page2_presets(
        &self,
        base_printer: Option<String>,
        template: bool,
    ) -> Result<String, JsValue> {
        let presets = ares_core::printer_page2_presets(
            self.catalog_json(),
            base_printer.as_deref(),
            template,
        )
        .map_err(|error| JsValue::from_str(&error.to_string()))?;
        serde_json::to_string(&presets).map_err(|error| JsValue::from_str(&error.to_string()))
    }

    #[wasm_bindgen(js_name = printerCreateNameExists)]
    pub fn printer_create_name_exists(&self, printer_name: &str) -> Result<bool, JsValue> {
        ares_core::printer_create_name_exists(self.catalog_json(), printer_name)
            .map_err(|error| JsValue::from_str(&error.to_string()))
    }

    #[wasm_bindgen(js_name = printerCreateMessage)]
    pub fn printer_create_message(
        &self,
        kind: &str,
        failures_json: &str,
    ) -> Result<String, JsValue> {
        let failures: Vec<String> = serde_json::from_str(failures_json)
            .map_err(|error| JsValue::from_str(&error.to_string()))?;
        Ok(match kind {
            "missing_filament" => ares_core::printer_create_missing_filament_message().to_owned(),
            "missing_process" => ares_core::printer_create_missing_process_message().to_owned(),
            "filament_failed" => ares_core::printer_create_filament_failed_message(&failures),
            "process_failed" => ares_core::printer_create_process_failed_message(&failures),
            "name_exists" => ares_core::PRINTER_NAME_EXISTS_MESSAGE.to_owned(),
            _ => return Err(JsValue::from_str("unknown printer create message")),
        })
    }

    #[wasm_bindgen(js_name = printerCreatePlan)]
    pub fn printer_create_plan(&self, input_json: &str) -> Result<String, JsValue> {
        let input: ares_core::PrinterCreateInput = serde_json::from_str(input_json)
            .map_err(|error| JsValue::from_str(&error.to_string()))?;
        let plan = ares_core::printer_create_plan(self.catalog_json(), &input)
            .map_err(|error| JsValue::from_str(&error.to_string()))?;
        serde_json::to_string(&plan).map_err(|error| JsValue::from_str(&error.to_string()))
    }

    #[wasm_bindgen(js_name = createPrinterPresets)]
    pub fn create_printer_presets(&self, request_json: &str) -> Result<String, JsValue> {
        let request: ares_core::CreatePrinterPresetsRequest = serde_json::from_str(request_json)
            .map_err(|error| JsValue::from_str(&error.to_string()))?;
        let result = ares_core::create_printer_presets(self.catalog_json(), &request)
            .map_err(|error| JsValue::from_str(&error.to_string()))?;
        serde_json::to_string(&result).map_err(|error| JsValue::from_str(&error.to_string()))
    }

    #[wasm_bindgen(js_name = customFilaments)]
    pub fn custom_filaments(&self) -> Result<String, JsValue> {
        let rows = ares_core::update_custom_filaments(self.catalog_json())
            .map_err(|error| JsValue::from_str(&error.to_string()))?;
        serde_json::to_string(&rows).map_err(|error| JsValue::from_str(&error.to_string()))
    }

    #[wasm_bindgen(js_name = presetConfig)]
    pub fn preset_config(&self, kind: &str, name: &str) -> Result<String, JsValue> {
        let config = ares_core::preset_config(self.catalog_json(), kind, name)
            .map_err(|error| JsValue::from_str(&error.to_string()))?;
        serde_json::to_string(&config).map_err(|error| JsValue::from_str(&error.to_string()))
    }

    #[wasm_bindgen(js_name = presetNameTaken)]
    pub fn preset_name_taken(&self, kind: &str, name: &str) -> Result<bool, JsValue> {
        ares_core::preset_name_taken(self.catalog_json(), kind, name)
            .map_err(|error| JsValue::from_str(&error.to_string()))
    }

    #[wasm_bindgen(js_name = presetCheckName)]
    pub fn preset_check_name(
        &self,
        kind: &str,
        name: &str,
        selected: Option<String>,
        context: Option<String>,
    ) -> Result<String, JsValue> {
        let check = ares_core::preset_check_name(
            self.catalog_json(),
            kind,
            name,
            selected.as_deref(),
            context.as_deref(),
        )
        .map_err(|error| JsValue::from_str(&error.to_string()))?;
        serde_json::to_string(&check).map_err(|error| JsValue::from_str(&error.to_string()))
    }

    #[wasm_bindgen(js_name = presetInfo)]
    pub fn preset_info(&self, kind: &str, name: &str) -> Result<String, JsValue> {
        let info = ares_core::preset_info(self.catalog_json(), kind, name)
            .map_err(|error| JsValue::from_str(&error.to_string()))?;
        serde_json::to_string(&info).map_err(|error| JsValue::from_str(&error.to_string()))
    }

    #[wasm_bindgen(js_name = presetDeletePrompt)]
    pub fn preset_delete_prompt(&self, kind: &str, name: &str) -> Result<String, JsValue> {
        let prompt = ares_core::preset_delete_prompt(self.catalog_json(), kind, name)
            .map_err(|error| JsValue::from_str(&error.to_string()))?;
        serde_json::to_string(&prompt).map_err(|error| JsValue::from_str(&error.to_string()))
    }

    #[wasm_bindgen(js_name = presetDeleteReplacement)]
    pub fn preset_delete_replacement(
        &self,
        kind: &str,
        name: &str,
        installed: &str,
    ) -> Result<String, JsValue> {
        let installed: Vec<String> = serde_json::from_str(installed)
            .map_err(|error| JsValue::from_str(&format!("invalid installed filaments: {error}")))?;
        let replacement = self
            .handle
            .delete_replacement(kind, name, &installed)
            .map_err(|error| JsValue::from_str(&error.to_string()))?;
        serde_json::to_string(&replacement).map_err(|error| JsValue::from_str(&error.to_string()))
    }

    #[wasm_bindgen(js_name = presetUserPresetsForPrinter)]
    pub fn preset_user_presets_for_printer(&self, printer: &str) -> Result<String, JsValue> {
        let presets = self
            .handle
            .user_presets_for_printer(printer)
            .map_err(|error| JsValue::from_str(&error.to_string()))?;
        let entries: Vec<serde_json::Value> = presets
            .into_iter()
            .map(|preset| {
                serde_json::json!({
                    "kind": match preset.kind {
                        ares_core::ProfileKind::Process => "process",
                        ares_core::ProfileKind::Filament => "filament",
                        ares_core::ProfileKind::Machine => "machine",
                    },
                    "name": preset.name,
                })
            })
            .collect();
        serde_json::to_string(&entries).map_err(|error| JsValue::from_str(&error.to_string()))
    }

    /// Selected printer bed model/texture and BBL flags, with `edits` applied
    /// to the selected printer preset, as JSON `BedAssets`.
    #[wasm_bindgen(js_name = bedAssets)]
    pub fn bed_assets(&self, name: &str, edits: &str, bed_type: &str) -> Result<String, JsValue> {
        let edits = ares_core::ConfigOverrides::from_json(edits.as_bytes())
            .map_err(|error| JsValue::from_str(&error.to_string()))?;
        let assets = ares_core::bed_assets(self.catalog_json(), name, &edits, bed_type)
            .map_err(|error| JsValue::from_str(&error.to_string()))?;
        serde_json::to_string(&assets).map_err(|error| JsValue::from_str(&error.to_string()))
    }

    /// Export dialog choices (`PresetExportChoices`) as JSON.
    #[wasm_bindgen(js_name = presetExportChoices)]
    pub fn preset_export_choices(&self) -> Result<String, JsValue> {
        let choices = self
            .handle
            .preset_export_choices()
            .map_err(|error| JsValue::from_str(&error.to_string()))?;
        serde_json::to_string(&choices).map_err(|error| JsValue::from_str(&error.to_string()))
    }

    /// Export one dialog radio's checked presets as a JS array of
    /// `{fileName, bytes}` archives. `bed_names` and `bed_files` are parallel
    /// JS arrays of value names and `Uint8Array` payloads.
    #[wasm_bindgen(js_name = exportPresetBundle)]
    pub fn export_preset_bundle(
        &self,
        request_json: &str,
        bed_names: js_sys::Array,
        bed_files: js_sys::Array,
    ) -> Result<js_sys::Array, JsValue> {
        #[derive(serde::Deserialize)]
        #[serde(rename_all = "camelCase")]
        struct Request {
            kind: ares_core::PresetExportKind,
            selected: Vec<String>,
            local_time: String,
        }
        let request: Request = serde_json::from_str(request_json)
            .map_err(|error| JsValue::from_str(&format!("invalid export request: {error}")))?;
        let mut files = std::collections::BTreeMap::new();
        for (name, bytes) in bed_names.iter().zip(bed_files.iter()) {
            let name = name
                .as_string()
                .ok_or_else(|| JsValue::from_str("invalid bed file name"))?;
            let bytes: js_sys::Uint8Array = bytes.unchecked_into();
            files.insert(name, bytes.to_vec());
        }
        let archives = self
            .handle
            .export_preset_bundle(&ares_core::PresetExportRequest {
                kind: request.kind,
                selected: request.selected,
                bed_files: files,
                local_time: request.local_time,
            })
            .map_err(|error| JsValue::from_str(&error.to_string()))?;
        let result = js_sys::Array::new();
        for archive in archives {
            let object = js_sys::Object::new();
            js_sys::Reflect::set(
                &object,
                &JsValue::from_str("fileName"),
                &JsValue::from_str(&archive.file_name),
            )?;
            let bytes = js_sys::Uint8Array::from(archive.bytes.as_slice());
            js_sys::Reflect::set(&object, &JsValue::from_str("bytes"), &bytes)?;
            result.push(&object);
        }
        Ok(result)
    }

    #[wasm_bindgen(js_name = presetTemperatureWarning)]
    pub fn preset_temperature_warning(
        &self,
        name: &str,
        edits: &str,
    ) -> Result<Option<String>, JsValue> {
        let edits = ares_core::ConfigOverrides::from_json(edits.as_bytes())
            .map_err(|error| JsValue::from_str(&error.to_string()))?;
        ares_core::preset_temperature_warning(self.catalog_json(), name, &edits)
            .map_err(|error| JsValue::from_str(&error.to_string()))
    }

    #[wasm_bindgen(js_name = presetCanDelete)]
    pub fn preset_can_delete(&self, kind: &str, name: &str) -> Result<bool, JsValue> {
        ares_core::preset_can_delete(self.catalog_json(), kind, name)
            .map_err(|error| JsValue::from_str(&error.to_string()))
    }

    #[wasm_bindgen(js_name = presetDirtyOptions)]
    pub fn preset_dirty_options(
        &self,
        kind: &str,
        name: &str,
        edits: &str,
        options: &str,
    ) -> Result<String, JsValue> {
        let request: serde_json::Value = serde_json::from_str(options)
            .map_err(|error| JsValue::from_str(&format!("invalid dirty options: {error}")))?;
        let deep = request
            .get("deep")
            .and_then(serde_json::Value::as_bool)
            .unwrap_or(true);
        let extruders_count = request
            .get("extrudersCount")
            .and_then(serde_json::Value::as_i64)
            .map(|count| count as i32);
        let edits = ares_core::ConfigOverrides::from_json(edits.as_bytes())
            .map_err(|error| JsValue::from_str(&error.to_string()))?;
        let keys = ares_core::preset_dirty_options_with_count(
            self.catalog_json(),
            ares_core::PresetRef { kind, name },
            &edits,
            extruders_count,
            deep,
        )
        .map_err(|error| JsValue::from_str(&error.to_string()))?;
        serde_json::to_string(&keys).map_err(|error| JsValue::from_str(&error.to_string()))
    }

    #[wasm_bindgen(js_name = presetSaveAs)]
    pub fn preset_save_as(
        &self,
        kind: &str,
        source: &str,
        name: &str,
        options: &str,
    ) -> Result<Vec<u8>, JsValue> {
        let request: serde_json::Value = serde_json::from_str(options)
            .map_err(|error| JsValue::from_str(&format!("invalid save request: {error}")))?;
        let edits = request
            .get("edits")
            .and_then(serde_json::Value::as_str)
            .ok_or_else(|| JsValue::from_str("missing save edits"))?;
        let edits = ares_core::ConfigOverrides::from_json(edits.as_bytes())
            .map_err(|error| JsValue::from_str(&error.to_string()))?;
        let options = match request.get("options") {
            Some(serde_json::Value::String(text)) => serde_json::from_str(text),
            Some(value) => serde_json::from_value(value.clone()),
            None => Ok(ares_core::PresetSaveOptions::default()),
        }
        .map_err(|error| JsValue::from_str(&format!("invalid save options: {error}")))?;
        ares_core::preset_save_as_with_options(
            self.catalog_json(),
            ares_core::PresetRef { kind, name: source },
            name,
            &edits,
            &options,
        )
        .map_err(|error| JsValue::from_str(&error.to_string()))
    }

    #[wasm_bindgen(js_name = deletePreset)]
    pub fn delete_preset(&mut self, kind: &str, name: &str) -> Result<bool, JsValue> {
        self.delete_preset_json(kind, name)
            .map_err(|error| JsValue::from_str(&error))
    }

    #[wasm_bindgen(js_name = replaceImport)]
    pub fn replace_import(&mut self, input: Vec<u8>, filename: String) -> Result<(), JsValue> {
        self.replace_import_json(&input, &filename)
            .map_err(|error| JsValue::from_str(&error))
    }

    #[wasm_bindgen(js_name = processConfig)]
    pub fn process_config(&self, name: &str) -> Result<String, JsValue> {
        self.preset_config("process", name)
    }

    #[wasm_bindgen(js_name = processDirtyOptions)]
    pub fn process_dirty_options(&self, name: &str, edits: &str) -> Result<String, JsValue> {
        let edits = ares_core::ConfigOverrides::from_json(edits.as_bytes())
            .map_err(|error| JsValue::from_str(&error.to_string()))?;
        let keys = ares_core::process_dirty_options(self.catalog_json(), name, &edits)
            .map_err(|error| JsValue::from_str(&error.to_string()))?;
        serde_json::to_string(&keys).map_err(|error| JsValue::from_str(&error.to_string()))
    }

    #[wasm_bindgen(js_name = processSaveAs)]
    pub fn process_save_as(
        &self,
        source: &str,
        name: &str,
        edits: &str,
        options: Option<String>,
    ) -> Result<Vec<u8>, JsValue> {
        let edits = ares_core::ConfigOverrides::from_json(edits.as_bytes())
            .map_err(|error| JsValue::from_str(&error.to_string()))?;
        let options = options
            .map(|options| {
                serde_json::from_str(&options)
                    .map_err(|error| JsValue::from_str(&format!("invalid save options: {error}")))
            })
            .transpose()?
            .unwrap_or_default();
        ares_core::process_save_as_with_options(self.catalog_json(), source, name, &edits, &options)
            .map_err(|error| JsValue::from_str(&error.to_string()))
    }

    #[wasm_bindgen(js_name = processNameTaken)]
    pub fn process_name_taken(&self, name: &str) -> bool {
        self.handle.process_name_taken(name)
    }

    /// Vendor, bed type, default material and nozzle data of a
    /// `printer_model`, as JSON `{vendor, not_support_bed_types,
    /// default_materials, nozzle_diameters}`.
    #[wasm_bindgen(js_name = printerModelInfo)]
    pub fn printer_model_info(&self, model: String) -> Result<String, JsValue> {
        self.printer_model_info_json(&model)
            .map_err(|error| JsValue::from_str(&error))
    }

    /// PresetBundle minimum and flush-layout normalization for a printer selection.
    #[wasm_bindgen(js_name = normalizeFilamentSlots)]
    pub fn normalize_filament_slots(
        &self,
        printer: String,
        state_json: String,
    ) -> Result<String, JsValue> {
        self.normalize_filament_slots_json(&printer, &state_json)
            .map_err(|error| JsValue::from_str(&error))
    }

    /// Return the AMS tray sync result without mutating the preset catalog.
    #[wasm_bindgen(js_name = syncAmsList)]
    pub fn sync_ams_list(&self, request_json: String) -> Result<String, JsValue> {
        self.sync_ams_list_json(&request_json)
            .map_err(|error| JsValue::from_str(&error))
    }

    /// Decode a Hub printer response, build its tray map, and run the AMS sync.
    #[wasm_bindgen(js_name = syncHubAmsList)]
    pub fn sync_hub_ams_list(
        &self,
        printer_json: String,
        project_json: String,
    ) -> Result<String, JsValue> {
        self.sync_hub_ams_list_json(&printer_json, &project_json)
            .map_err(|error| JsValue::from_str(&error))
    }

    /// The installed filament names (JSON string array) seeded like
    /// `PresetBundle::load_installed_filaments`, as a sorted JSON array.
    #[wasm_bindgen(js_name = installedFilaments)]
    pub fn installed_filaments(&self, installed_json: String) -> Result<String, JsValue> {
        self.installed_filaments_json(&installed_json)
            .map_err(|error| JsValue::from_str(&error))
    }

    /// `PresetBundle::update_compatible(Always)` over the filament slots, as a JSON array.
    #[wasm_bindgen(js_name = selectCompatibleFilaments)]
    pub fn select_compatible_filaments(
        &self,
        printer: String,
        process: Option<String>,
        filaments_json: String,
        installed_json: String,
    ) -> Result<String, JsValue> {
        self.select_compatible_filaments_json(
            (&printer, process.as_deref()),
            &filaments_json,
            &installed_json,
        )
        .map_err(|error| JsValue::from_str(&error))
    }

    /// Sets the `AppConfig` vendors section, JSON `{vendor: {model: [variant]}}`. The printer
    /// listings and `installedFilaments` then follow `set_visible_from_appconfig`.
    #[wasm_bindgen(js_name = setInstalledPrinters)]
    pub fn set_installed_printers(&mut self, installed_json: String) -> Result<(), JsValue> {
        self.set_installed_printers_json(&installed_json)
            .map_err(|error| JsValue::from_str(&error))
    }

    /// `find_system_preset_by_model_and_variant`: the preset name (JSON string or null).
    #[wasm_bindgen(js_name = systemPrinter)]
    pub fn system_printer(&self, model: String, variant: String) -> String {
        self.system_printer_json(&model, &variant)
    }

    /// The print a selection of `printer` holds (`PresetBundle::update_compatible` with
    /// `Always`): `current` while compatible, else the preferred compatible print, as a JSON
    /// string or null.
    #[wasm_bindgen(js_name = compatiblePrint)]
    pub fn compatible_print(
        &self,
        printer: String,
        current: Option<String>,
    ) -> Result<String, JsValue> {
        self.compatible_print_json(&printer, current.as_deref())
            .map_err(|error| JsValue::from_str(&error))
    }

    /// The setup guide's system filaments, JSON
    /// `[{name, vendor, filament_type, models: [[printer_model, printer_variant]]}]`.
    #[wasm_bindgen(js_name = guideFilaments)]
    pub fn guide_filaments(&self) -> Result<String, JsValue> {
        self.guide_filaments_json()
            .map_err(|error| JsValue::from_str(&error))
    }
}
