use super::PresetCatalog;

impl PresetCatalog {
    pub fn add_vendor_json(&mut self, vendor_json: &[u8]) -> Result<(), String> {
        self.handle
            .add_vendor(vendor_json)
            .map_err(|e| e.to_string())?;
        let trimmed = vendor_json
            .strip_prefix(b"\xef\xbb\xbf")
            .unwrap_or(vendor_json);
        let text = std::str::from_utf8(trimmed)
            .map_err(|error| format!("invalid vendor profile UTF-8: {error}"))?;
        self.json.push_vendor(text);
        Ok(())
    }

    pub fn add_import_json(&mut self, input: &[u8], filename: &str) -> Result<(), String> {
        let loaded_before = self.handle.loaded_bundle_is(self.json.as_str());
        let bundle = ares_core::parse_preset_bundle(input, filename).map_err(|e| e.to_string())?;
        let value = serde_json::to_value(&bundle)
            .map_err(|error| format!("preset bundle result cannot serialize: {error}"))?;
        let serialized = value.to_string();
        self.handle
            .add_import(input, filename)
            .map_err(|e| e.to_string())?;
        self.json.push_import(&serialized);
        let mut changes = Vec::new();
        profile_changes(&value, &mut changes)?;
        self.handle
            .refresh_loaded_bundle(self.json.as_str(), loaded_before, &changes)
            .map_err(|e| e.to_string())?;
        Ok(())
    }

    pub fn replace_import_json(&mut self, input: &[u8], filename: &str) -> Result<(), String> {
        let loaded_before = self.handle.loaded_bundle_is(self.json.as_str());
        let bundle = ares_core::parse_preset_bundle(input, filename).map_err(|e| e.to_string())?;
        let value = serde_json::to_value(&bundle)
            .map_err(|error| format!("preset bundle result cannot serialize: {error}"))?;
        let serialized = value.to_string();
        self.handle
            .replace_import(input, filename)
            .map_err(|e| e.to_string())?;
        if let Some(profile) = value["profiles"]
            .as_array()
            .and_then(|profiles| profiles.first())
        {
            let kind = profile["type"].as_str().unwrap_or("process");
            let name = profile["name"].as_str().unwrap_or("");
            self.json.replace_profile(kind, name, Some(&serialized));
        }
        let mut changes = Vec::new();
        profile_changes(&value, &mut changes)?;
        self.handle
            .refresh_loaded_bundle(self.json.as_str(), loaded_before, &changes)
            .map_err(|e| e.to_string())?;
        Ok(())
    }

    pub fn delete_preset_json(&mut self, kind: &str, name: &str) -> Result<bool, String> {
        let kind_value = match kind {
            "process" => ares_core::ProfileKind::Process,
            "machine" | "printer" => ares_core::ProfileKind::Machine,
            "filament" => ares_core::ProfileKind::Filament,
            _ => return Err("unsupported preset kind".to_owned()),
        };
        let loaded_before = self.handle.loaded_bundle_is(self.json.as_str());
        let deleted = self
            .handle
            .delete_preset(kind_value, name)
            .map_err(|error| error.to_string())?;
        if deleted {
            self.json.replace_profile(kind, name, None);
            self.handle
                .refresh_loaded_bundle(
                    self.json.as_str(),
                    loaded_before,
                    &[(kind_value, name.to_owned(), true)],
                )
                .map_err(|error| error.to_string())?;
        }
        Ok(deleted)
    }

    pub fn preset_compatible_value(
        &self,
        kind: &str,
        name: &str,
        printer: Option<&str>,
        process: Option<&str>,
    ) -> Result<bool, String> {
        let kind = match kind {
            "machine" | "printer" => ares_core::ProfileKind::Machine,
            "process" => ares_core::ProfileKind::Process,
            "filament" => ares_core::ProfileKind::Filament,
            _ => return Err("unsupported preset kind".to_owned()),
        };
        Ok(self.handle.preset_compatible(kind, name, printer, process))
    }

    pub fn dependency_choices_json(
        &self,
        kind: &str,
        active_printer: Option<&str>,
    ) -> Result<String, String> {
        let kind = match kind {
            "machine" | "printer" => ares_core::ProfileKind::Machine,
            "process" => ares_core::ProfileKind::Process,
            "filament" => ares_core::ProfileKind::Filament,
            _ => return Err("unsupported preset kind".to_owned()),
        };
        let choices = self
            .handle
            .dependency_choices(kind, active_printer)
            .map_err(|error| error.to_string())?;
        serde_json::to_string(&choices)
            .map_err(|error| format!("dependency choices cannot serialize: {error}"))
    }

    pub fn filter_compatible_json(
        &self,
        printer: &str,
        process: Option<&str>,
    ) -> Result<String, String> {
        let filtered = self
            .handle
            .filter_compatible(printer, process)
            .map_err(|error| error.to_string())?;
        serde_json::to_string(&filtered)
            .map_err(|error| format!("compatible preset result cannot serialize: {error}"))
    }

    pub fn printer_models_json(&self) -> Result<String, String> {
        serde_json::to_string(&self.handle.printer_models())
            .map_err(|error| format!("printer model listing cannot serialize: {error}"))
    }

    pub fn similar_printer_preset_json(
        &self,
        model: &str,
        variant: &str,
        current_name: &str,
        current_variant: &str,
    ) -> String {
        let current = ares_core::CurrentPrinter {
            name: current_name,
            printer_variant: current_variant,
        };
        serde_json::to_string(&self.handle.similar_printer_preset(model, variant, current))
            .unwrap_or_else(|_| "null".to_owned())
    }

    pub fn printer_preset_variant_json(&self, name: &str) -> String {
        serde_json::to_string(&self.handle.printer_preset_variant(name))
            .unwrap_or_else(|_| "null".to_owned())
    }

    pub fn printer_preset_of_variant_json(
        &self,
        variant: &str,
        current_name: &str,
        current_variant: &str,
    ) -> String {
        let current = ares_core::CurrentPrinter {
            name: current_name,
            printer_variant: current_variant,
        };
        serde_json::to_string(&self.handle.printer_preset_of_variant(variant, current))
            .unwrap_or_else(|_| "null".to_owned())
    }
}

fn profile_changes(
    value: &serde_json::Value,
    changes: &mut Vec<(ares_core::ProfileKind, String, bool)>,
) -> Result<(), String> {
    for profile in value["profiles"].as_array().into_iter().flatten() {
        let kind = match profile["type"].as_str() {
            Some("process") => ares_core::ProfileKind::Process,
            Some("filament") => ares_core::ProfileKind::Filament,
            Some("machine") => ares_core::ProfileKind::Machine,
            other => return Err(format!("invalid preset kind: {other:?}")),
        };
        let name = profile["name"]
            .as_str()
            .ok_or_else(|| "preset name is required".to_owned())?;
        changes.push((kind, name.to_owned(), false));
    }
    Ok(())
}
