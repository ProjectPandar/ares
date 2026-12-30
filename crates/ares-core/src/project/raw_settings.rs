//! Parse-time typed representation of raw `Metadata/project_settings.config`
//! values.
//!
//! The settings document keeps arbitrary preset keys that the typed
//! `ProjectSettings` does not model; the config block writer only needs each
//! key's export token (`GCode::append_full_config`), so values deserialize
//! into a typed tree and render tokens on demand without production code
//! holding dynamic JSON.

mod deserialize;
mod filament_variants;
mod grown;
mod legacy;
pub(crate) use filament_variants::SelfIndexRule;
pub(crate) use legacy::normalize_legacy_array;
mod numeric;

pub(crate) use deserialize::RawValueRef;

use std::collections::BTreeMap;

use serde::Deserialize;

/// Raw project settings keyed for the config block; `None` tokens keep the
/// key known (`nil`, `null`, and object placeholders) without an export value.
/// Only the map is serialized and compared. The other fields apply to this load.
#[derive(Clone, Debug, Default)]
pub(crate) struct ProjectSettingsRaw(
    BTreeMap<String, RawConfigValue>,
    // The flush matrix still needs to know if we grew the filament palette
    // (OrcaSlicer.cpp:3855–3866).
    bool,
    // Last bound option if the embedded JSON reader stopped mid-document.
    Option<&'static str>,
    // bbs_3mf.cpp:2806-2810: parse failure recorded for the CLI log.
    Option<String>,
    // Config.cpp:1055,1065: values of a wrong JSON type for the CLI log.
    Vec<String>,
    // The CLI override supplied filament_colour without a project palette.
    bool,
    // The nozzles the presets loaded, if the CLI override replaced nozzle_diameter.
    Option<usize>,
);

impl ProjectSettingsRaw {
    pub(crate) fn embedded_type_errors(&self) -> &[String] {
        &self.4
    }

    pub(crate) fn cli_palette_only(&self) -> bool {
        self.5
    }

    pub(crate) fn note_cli_palette_only(&mut self) {
        self.5 = true;
    }

    /// `new_extruder_count` (`OrcaSlicer.cpp:3397-3402`), read before the command line
    /// applies its own `nozzle_diameter` (`:4168`).
    pub(crate) fn loaded_nozzle_count(&self) -> usize {
        self.6
            .unwrap_or_else(|| self.decoded_vector_len("nozzle_diameter"))
    }

    pub(crate) fn note_loaded_nozzle_count(&mut self) {
        self.6 = Some(self.loaded_nozzle_count().max(1));
    }

    pub(crate) fn embedded_parse_error(&self) -> Option<&str> {
        self.3.as_deref()
    }

    pub(crate) fn set_embedded_parse_error(&mut self, reason: String) {
        self.3 = Some(reason);
    }

    pub(crate) fn extend(&mut self, values: impl IntoIterator<Item = (String, RawConfigValue)>) {
        self.0.extend(values);
    }

    pub(crate) fn insert_strings(&mut self, key: &str, values: &[String]) {
        self.0.insert(
            key.to_owned(),
            RawConfigValue::List(values.iter().cloned().map(RawConfigValue::Text).collect()),
        );
    }

    pub(crate) fn carry_load_interruption(&mut self, source: &Self) {
        self.2 = source.2;
    }

    pub(crate) fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    pub(crate) fn contains_key(&self, key: &str) -> bool {
        self.0.contains_key(key)
    }

    pub(crate) fn get(&self, key: &str) -> Option<&RawConfigValue> {
        self.0.get(key)
    }

    pub(crate) fn get_mut(&mut self, key: &str) -> Option<&mut RawConfigValue> {
        self.0.get_mut(key)
    }

    pub(crate) fn insert(&mut self, key: String, value: RawConfigValue) {
        self.0.insert(key, value);
    }

    pub(crate) fn remove(&mut self, key: &str) {
        self.0.remove(key);
    }

    /// Project-config keys created by `option<...>(key, true)` while
    /// `OrcaSlicer.cpp::run` loads a BBL 3MF, before the preset refresh at
    /// `:3167-3200`. Their FullPrintConfig defaults stay in the project when
    /// the refresh keeps unlisted values (`refresh_unlisted == false`).
    pub(crate) fn seed_cli_project_config_defaults(&mut self) -> Result<(), crate::SliceError> {
        // OrcaSlicer.cpp:1822 printer_model, :1825 printer_extruder_variant,
        // :1826 print_extruder_variant, :1894 upward_compatible_machine,
        // :1895 print_compatible_printers, :1896 different_settings_to_system,
        // :1899 printable_area.
        const KEYS: &[&str] = &[
            "printer_model",
            "printer_extruder_variant",
            "print_extruder_variant",
            "upward_compatible_machine",
            "print_compatible_printers",
            "different_settings_to_system",
            "printable_area",
        ];
        for key in KEYS {
            if !self.contains_key(key)
                && let Some(value) = crate::profiles::filament_preset_default_value(key)?
            {
                self.insert((*key).to_owned(), value);
            }
        }
        Ok(())
    }

    /// Applies the shared upstream deserializer normalizations for the
    /// 3MF embedded raw: empty strings on vector-kind options become
    /// empty vectors (`ConfigOptionStrings::deserialize`,
    /// `Config.hpp:1153-1159`) and scalar strings become single-element
    /// vectors (`ConfigOptionVector::deserialize`, `Config.hpp:868-887`,
    /// reached for every JSON string via `set_deserialize`,
    /// `Config.cpp:927-929`) — the same semantics preset documents get
    /// through `json_deserialize::deserialize_preset_config`.
    pub(crate) fn normalize_option_scalars(&mut self) -> Result<(), String> {
        crate::options::json_deserialize::normalize_unknown_wire_substitutions(&mut self.0);
        self.normalize_wire_vector_shapes()
    }

    /// The 3MF load's wire substitutions alone (`Config.cpp:654-676`) for
    /// the EMBEDDED raw, before CLI overrides merge in: override values
    /// reach the config through their own deserialization rule and are not
    /// substituted.
    /// `DynamicPrintConfig::load_from_json` (`Config.cpp:905-990`) hands
    /// only JSON strings (`:927-929`) and arrays to `set_deserialize`;
    /// every other scalar JSON type hits the `invalid json type`
    /// else-branch and the key is never set, so the option keeps its
    /// default. Applied at the project settings load boundary before any
    /// per-key deserialization, so dropped keys fall back to defaults
    /// exactly like upstream (bools then resolve through
    /// `ConfigOptionBool::deserialize`, `Config.hpp:1828-1848`, with the
    /// `enum_looks_like_true_value` retry, `Config.hpp:96-99`).
    pub(crate) fn drop_invalid_wire_scalars(&mut self) {
        self.0.retain(|_, value| {
            !matches!(
                value,
                RawConfigValue::Number(_) | RawConfigValue::Flag(_) | RawConfigValue::Null
            )
        });
    }

    /// Rewrites composites performed by `ConfigBase::load_from_json` after
    /// the embedded JSON has been decoded. Later typed config application
    /// intentionally does not repeat this step.
    pub(crate) fn normalize_loaded_composites(&mut self) {
        let Some(RawConfigValue::Text(thumbnails)) = self.get("thumbnails") else {
            return;
        };
        let default_format = match self.get("thumbnails_format") {
            Some(RawConfigValue::Text(format)) => Some(format.as_str()),
            _ => None,
        };
        let Ok(definitions) = crate::parse_thumbnail_definitions(thumbnails, default_format) else {
            return;
        };
        if definitions.is_empty() {
            return;
        }
        let value = crate::options::legacy::format_thumbnail_definitions(&definitions);
        self.insert("thumbnails".to_owned(), RawConfigValue::Text(value));
    }

    pub(crate) fn normalize_authored_preset_vectors(&mut self) -> Result<(), String> {
        crate::options::json_deserialize::normalize_authored_preset_vectors(&mut self.0)
    }

    /// The vector-shape normalizations without the wire substitutions,
    /// for a raw that already carries override values on top of the
    /// normalized embedded config.
    pub(crate) fn normalize_wire_vector_shapes(&mut self) -> Result<(), String> {
        crate::options::json_deserialize::normalize_empty_vector_strings(&mut self.0);
        crate::options::json_deserialize::normalize_scalar_vector_strings(&mut self.0, self.2)
    }

    /// `Config.cpp:945-1001` binds homogeneous string arrays on scalar options.
    /// After the first `handle_legacy` pass renames the key with an empty wire,
    /// `parse_str_arr` joins the array for `set_deserialize` (`Config.cpp:577-579`).
    /// `Slic3r::validate` and export then see the bound scalar, not the array.
    pub(crate) fn normalize_scalar_arrays(&mut self) -> Result<(), String> {
        crate::options::json_deserialize::normalize_scalar_arrays(&mut self.0)
    }

    pub(crate) fn entries(&self) -> impl Iterator<Item = (&String, &RawConfigValue)> {
        self.0.iter()
    }

    /// The post-`handle_legacy` flat map, for the `is_value_valid` range
    /// loop (`PrintConfig.cpp:10519-10559`) which reads `cfg.keys()`.
    pub(crate) fn as_map(&self) -> &BTreeMap<String, RawConfigValue> {
        &self.0
    }

    /// Consumes the raw view into its typed tree (`RawConfigValue::Object`),
    /// a serde `Deserializer` for the typed builders.
    pub(crate) fn into_object(self) -> RawConfigValue {
        RawConfigValue::Object(self.into_entries())
    }

    pub(crate) fn into_entries(self) -> BTreeMap<String, RawConfigValue> {
        self.0
    }

    /// Extends with another raw view; later keys win (`extend` semantics).
    pub(crate) fn extend_raw(&mut self, other: &Self) {
        self.0.extend(
            other
                .0
                .iter()
                .map(|(key, value)| (key.clone(), value.clone())),
        );
    }

    /// Export-echo view: every entry renders through `option_token`,
    /// which serializes Floats-kind vectors the way upstream
    /// `ConfigOptionFloats::serialize` does (per-element `%g`, comma
    /// join) — a non-float element is invalid input, not a verbatim
    /// echo.
    pub(crate) fn iter(&self) -> impl Iterator<Item = Result<(&str, Option<String>), String>> {
        self.0
            .iter()
            .map(|(key, value)| value.option_token(key).map(|token| (key.as_str(), token)))
    }
}

#[derive(Clone, Debug, Deserialize, PartialEq, serde::Serialize)]
#[serde(untagged)]
pub(crate) enum RawConfigValue {
    Text(String),
    Number(serde_json::Number),
    Flag(bool),
    List(Vec<RawConfigValue>),
    Object(BTreeMap<String, RawConfigValue>),
    Null,
}

impl RawConfigValue {
    /// Raw coStrings retain logical slots for typed deserialization; only
    /// export renders `escape_strings_cstyle` (Config.cpp:72-120).
    pub(crate) fn option_token(&self, key: &str) -> Result<Option<String>, String> {
        use crate::options::registry::{OptionValueKind, option_definition};
        let definition = option_definition(key);
        if definition.is_some_and(|definition| definition.kind == OptionValueKind::String)
            && let Self::Text(text) = self
        {
            return Ok(Some(crate::options::escape_scalar_string(text)));
        }
        if definition.is_some_and(|definition| definition.kind == OptionValueKind::Strings)
            && let Self::List(values) = self
        {
            let count = values.len();
            let rendered = values
                .iter()
                .map(|value| match value {
                    Self::Text(text) => crate::options::escape_string_vector_element(text, count),
                    _ => unreachable!("normalized coStrings contain logical string slots"),
                })
                .collect::<Vec<_>>();
            return Ok(Some(rendered.join(";")));
        }
        if let Some(definition) = definition
            && numeric::is_vector(definition.kind)
            && let Self::List(values) = self
        {
            return numeric::token(values, definition.kind, key);
        }
        Ok(self.token())
    }

    /// `ConfigOptionVector::get_at(index)` equivalent: lists return their
    /// element, scalars return themselves at index 0 only.
    pub(crate) fn element(&self, index: usize) -> Option<&RawConfigValue> {
        match self {
            Self::List(values) => values.get(index),
            value if index == 0 => Some(value),
            _ => None,
        }
    }

    pub(crate) fn len(&self) -> usize {
        match self {
            Self::List(values) => values.len(),
            Self::Null => 0,
            _ => 1,
        }
    }

    /// Renders the export token; `nil` strings, `null`, and object
    /// placeholders stay without a value and lists join their renderable
    /// items with `;`.
    pub(crate) fn token(&self) -> Option<String> {
        match self {
            Self::Text(text) => (text != "nil").then(|| text.clone()),
            Self::Number(number) => Some(number.to_string()),
            Self::Flag(flag) => Some(if *flag {
                "1".to_owned()
            } else {
                "0".to_owned()
            }),
            Self::List(values) => {
                let rendered: Vec<String> = values
                    .iter()
                    .filter_map(|item| match item {
                        Self::Text(text) if text != "nil" => Some(text.clone()),
                        Self::Number(number) => Some(number.to_string()),
                        _ => None,
                    })
                    .collect();
                (!rendered.is_empty()).then(|| render_list_token(&rendered))
            }
            Self::Object(_) | Self::Null => None,
        }
    }
}

fn render_list_token(rendered: &[String]) -> String {
    // A single empty string element serializes quoted
    // (`ConfigOptionString::serialize` wraps `escape_string_cstyle`);
    // multi-element joins stay raw.
    if rendered.len() == 1 && rendered[0].is_empty() {
        return "\"\"".to_owned();
    }
    rendered.join(";")
}
