use serde::Deserialize;
use serde_json::value::RawValue;

use super::PresetCatalog;

const EMPTY_CATALOG: &str = r#"{"vendors":[],"imports":[]}"#;
const VENDORS_PREFIX_LEN: usize = r#"{"vendors":["#.len();
const EMPTY_IMPORTS_SUFFIX: &str = r#"],"imports":[]}"#;

/// Single-buffer `{"vendors":[...],"imports":[...]}` builder that avoids keeping
/// duplicate multi-MB vendor strings alongside a second concatenated cache string.
pub(super) struct CatalogJson {
    buf: String,
    vendors_end: Option<usize>,
    has_vendors: bool,
    has_imports: bool,
}

#[derive(Deserialize)]
struct RawCatalogEnvelope<'a> {
    #[serde(borrow, default)]
    vendors: Vec<&'a RawValue>,
    #[serde(borrow, default)]
    imports: Vec<&'a RawValue>,
}

impl CatalogJson {
    pub(super) fn new() -> Self {
        Self {
            buf: String::from(EMPTY_CATALOG),
            vendors_end: Some(VENDORS_PREFIX_LEN),
            has_vendors: false,
            has_imports: false,
        }
    }

    fn from_raw(mut buf: String) -> Self {
        if buf.starts_with('\u{feff}') {
            buf.drain(..'\u{feff}'.len_utf8());
        }
        Self {
            buf,
            vendors_end: None,
            has_vendors: false,
            has_imports: false,
        }
    }

    fn as_str(&self) -> &str {
        &self.buf
    }

    fn ensure_structured(&mut self) {
        if self.vendors_end.is_some() {
            return;
        }
        let parsed: RawCatalogEnvelope<'_> =
            serde_json::from_str(&self.buf).expect("validated catalog JSON");
        let mut rebuilt = String::with_capacity(self.buf.len() + 27);
        rebuilt.push_str(r#"{"vendors":["#);
        for (i, vendor) in parsed.vendors.iter().enumerate() {
            if i > 0 {
                rebuilt.push(',');
            }
            rebuilt.push_str(vendor.get());
        }
        let vendors_end = rebuilt.len();
        rebuilt.push_str(r#"],"imports":["#);
        for (i, import) in parsed.imports.iter().enumerate() {
            if i > 0 {
                rebuilt.push(',');
            }
            rebuilt.push_str(import.get());
        }
        rebuilt.push_str("]}");
        self.has_vendors = !parsed.vendors.is_empty();
        self.has_imports = !parsed.imports.is_empty();
        self.buf = rebuilt;
        self.vendors_end = Some(vendors_end);
    }

    fn push_vendor(&mut self, vendor: &str) {
        self.ensure_structured();
        let end = self.vendors_end.expect("structured catalog buffer");
        if !self.has_imports {
            self.buf.truncate(end);
            if self.has_vendors {
                self.buf.push(',');
            }
            self.buf.push_str(vendor);
            let new_end = self.buf.len();
            self.buf.push_str(EMPTY_IMPORTS_SUFFIX);
            self.vendors_end = Some(new_end);
        } else {
            let tail = self.buf[end..].to_owned();
            self.buf.truncate(end);
            if self.has_vendors {
                self.buf.push(',');
            }
            self.buf.push_str(vendor);
            self.vendors_end = Some(self.buf.len());
            self.buf.push_str(&tail);
        }
        self.has_vendors = true;
    }

    fn push_import(&mut self, import: &str) {
        self.ensure_structured();
        self.buf.truncate(self.buf.len() - 2);
        if self.has_imports {
            self.buf.push(',');
        }
        self.buf.push_str(import);
        self.buf.push_str("]}");
        self.has_imports = true;
    }

    pub(super) fn replace_profile(&mut self, kind: &str, name: &str, replacement: Option<&str>) {
        self.ensure_structured();
        let parsed: RawCatalogEnvelope<'_> =
            serde_json::from_str(&self.buf).expect("validated catalog JSON");
        let vendors: Vec<String> = parsed.vendors.iter().map(|v| v.get().to_owned()).collect();
        let mut imports: Vec<String> = Vec::new();
        let mut replaced = false;
        for import in parsed.imports {
            let value: serde_json::Value =
                serde_json::from_str(import.get()).expect("validated import JSON");
            let matches = value
                .get("profiles")
                .and_then(serde_json::Value::as_array)
                .is_some_and(|profiles| {
                    profiles.iter().any(|profile| {
                        profile.get("type").and_then(serde_json::Value::as_str) == Some(kind)
                            && profile.get("name").and_then(serde_json::Value::as_str) == Some(name)
                    })
                });
            if matches {
                if let Some(replacement) = replacement {
                    imports.push(replacement.to_owned());
                }
                replaced = true;
            } else {
                imports.push(import.get().to_owned());
            }
        }
        if let Some(replacement) = replacement
            && !replaced
        {
            imports.push(replacement.to_owned());
        }
        let mut rebuilt = String::from(r#"{"vendors":["#);
        rebuilt.push_str(&vendors.join(","));
        let vendors_end = rebuilt.len();
        rebuilt.push_str(r#"],"imports":["#);
        rebuilt.push_str(&imports.join(","));
        rebuilt.push_str("]}");
        self.buf = rebuilt;
        self.vendors_end = Some(vendors_end);
        self.has_vendors = !vendors.is_empty();
        self.has_imports = !imports.is_empty();
    }
}

impl PresetCatalog {
    pub fn from_json_str(catalog_json: String) -> Result<Self, String> {
        let handle = ares_core::PresetCatalogHandle::from_json(&catalog_json)
            .map_err(|error| error.to_string())?;
        Ok(Self {
            handle,
            json: CatalogJson::from_raw(catalog_json),
        })
    }

    pub(crate) fn catalog_json(&self) -> &str {
        self.json.as_str()
    }

    pub fn load_preset_bundle_json(&self) -> Result<(), String> {
        ares_core::load_preset_bundle(self.catalog_json()).map_err(|error| error.to_string())
    }

    pub fn set_installed_printers_json(&mut self, installed_json: &str) -> Result<(), String> {
        let installed = serde_json::from_str(installed_json)
            .map_err(|error| format!("invalid installed printers JSON: {error}"))?;
        self.handle.set_installed_printers(installed);
        Ok(())
    }

    pub fn system_printer_json(&self, model: &str, variant: &str) -> String {
        serde_json::to_string(&self.handle.system_printer(model, variant))
            .unwrap_or_else(|_| "null".to_owned())
    }

    pub fn compatible_print_json(
        &self,
        printer: &str,
        current: Option<&str>,
    ) -> Result<String, String> {
        let print = self
            .handle
            .compatible_print(printer, current)
            .map_err(|error| error.to_string())?;
        serde_json::to_string(&print)
            .map_err(|error| format!("compatible print cannot serialize: {error}"))
    }

    pub fn guide_filaments_json(&self) -> Result<String, String> {
        serde_json::to_string(&self.handle.guide_filaments())
            .map_err(|error| format!("guide filaments cannot serialize: {error}"))
    }

    pub fn sync_ams_list_json(&self, request_json: &str) -> Result<String, String> {
        let request: ares_core::AmsSyncRequest = serde_json::from_str(request_json)
            .map_err(|error| format!("invalid AMS sync request JSON: {error}"))?;
        let result = self
            .handle
            .sync_ams_list(&request)
            .map_err(|error| error.to_string())?;
        serde_json::to_string(&result)
            .map_err(|error| format!("AMS sync result cannot serialize: {error}"))
    }

    pub fn sync_hub_ams_list_json(
        &self,
        printer_json: &str,
        project_json: &str,
    ) -> Result<String, String> {
        let project: ares_core::AmsSyncProject = serde_json::from_str(project_json)
            .map_err(|error| format!("invalid Hub AMS project JSON: {error}"))?;
        let result = self
            .handle
            .sync_hub_ams_list(printer_json.as_bytes(), project)
            .map_err(|error| error.to_string())?;
        serde_json::to_string(&result)
            .map_err(|error| format!("Hub AMS sync result cannot serialize: {error}"))
    }

    pub fn normalize_filament_slots_json(
        &self,
        printer: &str,
        state_json: &str,
    ) -> Result<String, String> {
        let state: ares_core::FilamentSlotState = serde_json::from_str(state_json)
            .map_err(|error| format!("invalid filament slot state: {error}"))?;
        let state = self
            .handle
            .normalize_filament_slots(printer, state)
            .map_err(|error| error.to_string())?;
        serde_json::to_string(&state)
            .map_err(|error| format!("filament slot state cannot serialize: {error}"))
    }

    pub fn preset_values_json(
        &self,
        kind: &str,
        names_json: &str,
        keys_json: &str,
    ) -> Result<String, String> {
        let kind = match kind {
            "machine" => ares_core::ProfileKind::Machine,
            "process" => ares_core::ProfileKind::Process,
            "filament" => ares_core::ProfileKind::Filament,
            _ => return Err(format!("unknown preset kind '{kind}'")),
        };
        let names: Vec<String> = serde_json::from_str(names_json)
            .map_err(|error| format!("invalid preset names JSON: {error}"))?;
        let keys: Vec<String> = serde_json::from_str(keys_json)
            .map_err(|error| format!("invalid option keys JSON: {error}"))?;
        let keys: Vec<&str> = keys.iter().map(String::as_str).collect();
        let values = self
            .handle
            .preset_values(kind, &names, &keys)
            .map_err(|error| error.to_string())?;
        serde_json::to_string(&values)
            .map_err(|error| format!("preset values cannot serialize: {error}"))
    }

    pub fn printer_model_info_json(&self, model: &str) -> Result<String, String> {
        let info = self
            .handle
            .printer_model_info(model)
            .map_err(|error| error.to_string())?;
        serde_json::to_string(&info)
            .map_err(|error| format!("printer model info cannot serialize: {error}"))
    }

    pub fn installed_filaments_json(&self, installed_json: &str) -> Result<String, String> {
        let installed: Vec<String> = serde_json::from_str(installed_json)
            .map_err(|error| format!("invalid installed filaments JSON: {error}"))?;
        let installed = self
            .handle
            .installed_filaments(&installed)
            .map_err(|error| error.to_string())?;
        serde_json::to_string(&installed)
            .map_err(|error| format!("installed filaments cannot serialize: {error}"))
    }

    pub fn select_compatible_filaments_json(
        &self,
        selection: (&str, Option<&str>),
        filaments_json: &str,
        installed_json: &str,
    ) -> Result<String, String> {
        let filaments: Vec<String> = serde_json::from_str(filaments_json)
            .map_err(|error| format!("invalid filaments JSON: {error}"))?;
        let installed: Vec<String> = serde_json::from_str(installed_json)
            .map_err(|error| format!("invalid installed filaments JSON: {error}"))?;
        let selected = self
            .handle
            .select_compatible_filaments(selection, &filaments, &installed)
            .map_err(|error| error.to_string())?;
        serde_json::to_string(&selected)
            .map_err(|error| format!("selected filaments cannot serialize: {error}"))
    }

    pub fn printers_json(&self) -> Result<String, String> {
        serde_json::to_string(&self.handle.printers())
            .map_err(|error| format!("printer listing cannot serialize: {error}"))
    }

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
        let bundle = ares_core::parse_preset_bundle(input, filename).map_err(|e| e.to_string())?;
        let serialized = serde_json::to_string(&bundle)
            .map_err(|error| format!("preset bundle result cannot serialize: {error}"))?;
        self.handle
            .add_import(input, filename)
            .map_err(|e| e.to_string())?;
        self.json.push_import(&serialized);
        Ok(())
    }

    pub fn replace_import_json(&mut self, input: &[u8], filename: &str) -> Result<(), String> {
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
        Ok(())
    }

    pub fn delete_preset_json(&mut self, kind: &str, name: &str) -> Result<bool, String> {
        let kind_value = match kind {
            "process" => ares_core::ProfileKind::Process,
            "machine" | "printer" => ares_core::ProfileKind::Machine,
            "filament" => ares_core::ProfileKind::Filament,
            _ => return Err("unsupported preset kind".to_owned()),
        };
        let deleted = self
            .handle
            .delete_preset(kind_value, name)
            .map_err(|error| error.to_string())?;
        if deleted {
            self.json.replace_profile(kind, name, None);
        }
        Ok(deleted)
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
}
