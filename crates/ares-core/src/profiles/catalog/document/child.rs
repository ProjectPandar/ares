use std::collections::BTreeMap;

use serde::{Deserialize, Deserializer, de::Error};

use crate::project::raw_settings::RawConfigValue;

/// Original option values with a validated preset name.
#[derive(Clone)]
pub(in crate::profiles) struct ProfileDocument {
    pub kind: String,
    pub name: String,
    pub inherits: Option<String>,
    pub instantiation: Option<String>,
    pub includes: Vec<String>,
    pub preserve_default_thumbnails: bool,
    pub legacy_normalized: bool,
    pub source_label: String,
    pub from_bundle: bool,
    pub fields: BTreeMap<String, RawConfigValue>,
}

#[derive(Deserialize)]
pub(super) struct RawProfileDocument {
    #[serde(rename = "type", default)]
    kind: String,
    #[serde(default, deserialize_with = "present")]
    name: Option<String>,
    #[serde(default)]
    inherits: Option<String>,
    #[serde(default, deserialize_with = "present")]
    instantiation: Option<Option<String>>,
    #[serde(
        rename = "include",
        default,
        deserialize_with = "super::deserialize_includes"
    )]
    includes: Vec<String>,
    #[serde(flatten)]
    fields: BTreeMap<String, RawConfigValue>,
}

fn present<'de, D: Deserializer<'de>, T: Deserialize<'de>>(
    deserializer: D,
) -> Result<Option<T>, D::Error> {
    T::deserialize(deserializer).map(Some)
}

impl RawProfileDocument {
    pub(super) fn bind<E: Error>(mut self, row_name: Option<&str>) -> Result<ProfileDocument, E> {
        // `Preset::save` writes no type; the settings id names it. A file of the command line
        // keeps its empty type, which is refused (OrcaSlicer.cpp:2295, 2431).
        if self.kind.is_empty() {
            self.kind = if self.fields.contains_key("printer_settings_id") {
                "machine".to_owned()
            } else if self.fields.contains_key("print_settings_id") {
                "process".to_owned()
            } else if self.fields.contains_key("filament_settings_id") {
                "filament".to_owned()
            } else {
                String::new()
            };
        }
        self.bind_with_decode(row_name, true)
    }

    fn bind_with_decode<E: Error>(
        mut self,
        row_name: Option<&str>,
        decode_strings: bool,
    ) -> Result<ProfileDocument, E> {
        // PresetBundle.cpp:8439–8454 binds an unnamed include template to its row.
        if let Some(row_name) = row_name
            && self.nameless_template()
        {
            self.name = Some(row_name.to_owned());
            self.instantiation = Some(Some("false".to_owned()));
            self.fields.retain(|key, _| !template_metadata(key));
        }
        if decode_strings {
            crate::options::json_deserialize::decode_document_scalar_strings(&mut self.fields)
                .map_err(E::custom)?;
        }
        if self.kind.is_empty() {
            self.kind = if self.fields.contains_key("printer_settings_id") {
                "machine".to_owned()
            } else if self.fields.contains_key("print_settings_id") {
                "process".to_owned()
            } else if self.fields.contains_key("filament_settings_id") {
                "filament".to_owned()
            } else {
                String::new()
            };
        }
        Ok(ProfileDocument {
            kind: self.kind,
            name: self.name.ok_or_else(|| E::missing_field("name"))?,
            inherits: self.inherits,
            instantiation: self.instantiation.flatten(),
            includes: self.includes,
            preserve_default_thumbnails: false,
            legacy_normalized: false,
            source_label: String::new(),
            from_bundle: false,
            fields: self.fields,
        })
    }

    fn nameless_template(&self) -> bool {
        self.name.as_deref().is_none_or(str::is_empty)
            && matches!(
                self.instantiation.as_ref().map(Option::as_deref),
                None | Some(Some(""))
            )
            && self.fields.iter().all(|(key, value)| {
                !template_metadata(key)
                    || matches!(value, RawConfigValue::Text(text) if text.is_empty())
            })
    }
}

fn template_metadata(key: &str) -> bool {
    key.eq_ignore_ascii_case("name") || key.eq_ignore_ascii_case("instantiation")
}

impl<'de> Deserialize<'de> for ProfileDocument {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        RawProfileDocument::deserialize(deserializer)?.bind(None)
    }
}

impl ProfileDocument {
    pub(in crate::profiles) fn deserialize_sanitized<'de, D: Deserializer<'de>>(
        deserializer: D,
    ) -> Result<Self, D::Error> {
        RawProfileDocument::deserialize(deserializer)?.bind_with_decode(None, false)
    }

    pub(in crate::profiles) fn from_catalog_vendor_file(
        bytes: &[u8],
        row_name: Option<&str>,
    ) -> Result<Self, String> {
        let document: RawProfileDocument = crate::nlohmann_json::parse_prefer_serde(bytes)?;
        document
            .bind(row_name)
            .map_err(|error: serde_json::Error| error.to_string())
    }

    pub(in crate::profiles) fn values(&self) -> BTreeMap<String, RawConfigValue> {
        let mut values = self.fields.clone();
        values.insert("type".to_owned(), RawConfigValue::Text(self.kind.clone()));
        values.insert("name".to_owned(), RawConfigValue::Text(self.name.clone()));
        for (key, value) in [
            ("inherits", &self.inherits),
            ("instantiation", &self.instantiation),
        ] {
            if let Some(value) = value {
                values.insert(key.to_owned(), RawConfigValue::Text(value.clone()));
            }
        }
        values
    }
}
