use std::collections::BTreeMap;

use serde::{
    Deserialize, Deserializer,
    de::{
        DeserializeSeed, Error, IgnoredAny, IntoDeserializer, MapAccess, Visitor,
        value::MapAccessDeserializer,
    },
};

use crate::project::raw_settings::RawConfigValue;

#[derive(Deserialize)]
pub(in crate::profiles) struct CatalogInput {
    pub vendors: Vec<VendorInput>,
    pub imports: Vec<ImportedProfiles>,
}

#[derive(Deserialize)]
pub(in crate::profiles) struct VendorInput {
    /// `VendorProfile::id`, the vendor index file stem that keys `PresetBundle::vendors`
    /// (`PresetBundle.cpp:7951-7962`).
    pub id: String,
    pub index: VendorIndex,
    pub files: BTreeMap<String, ProfileDocument>,
}

#[derive(Deserialize)]
pub(in crate::profiles) struct VendorIndex {
    pub name: String,
    #[serde(default)]
    pub version: String,
    #[serde(default)]
    pub machine_model_list: Vec<VendorModelEntry>,
    #[serde(default)]
    pub machine_list: Vec<VendorEntry>,
    #[serde(default)]
    pub process_list: Vec<VendorEntry>,
    #[serde(default)]
    pub filament_list: Vec<VendorEntry>,
}

#[derive(Deserialize)]
pub(in crate::profiles) struct VendorEntry {
    pub sub_path: String,
}

/// `machine_model_list` entry: `name` is the model id
/// (`PresetBundle.cpp:4718`, `model.id = machine_model.first`).
#[derive(Deserialize)]
pub(in crate::profiles) struct VendorModelEntry {
    pub name: String,
    pub sub_path: String,
}

#[derive(Deserialize)]
pub(super) struct ImportedProfiles {
    pub profiles: Vec<ProfileDocument>,
}

/// Transport-only original option values. Typed option builders still own
/// interpretation; retaining these values also supplies config-export key/nil
/// provenance without introducing dynamic serde_json values in production.
#[derive(Clone, Deserialize)]
pub(in crate::profiles) struct ProfileDocument {
    #[serde(rename = "type", default)]
    pub kind: String,
    pub name: String,
    #[serde(default)]
    pub inherits: Option<String>,
    #[serde(default)]
    pub instantiation: Option<String>,
    #[serde(rename = "include", default, deserialize_with = "deserialize_includes")]
    pub includes: Vec<String>,
    #[serde(skip)]
    pub preserve_default_thumbnails: bool,
    #[serde(flatten)]
    pub fields: BTreeMap<String, RawConfigValue>,
}

pub(in crate::profiles) fn deserialize_includes<'de, D: serde::Deserializer<'de>>(
    deserializer: D,
) -> Result<Vec<String>, D::Error> {
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum Names {
        One(String),
        Many(Vec<String>),
    }
    Ok(match Names::deserialize(deserializer)? {
        Names::One(name) => vec![name],
        Names::Many(names) => names,
    })
}

/// Parsed vendor manifest (`PresetBundle.cpp:4712-4821`): carries the vendor
/// identity and list of profile `sub_path`s so hosts can read profile files
/// once from disk and feed raw bytes directly without JSON re-serialization.
pub struct VendorManifest {
    pub(in crate::profiles) id: String,
    pub(in crate::profiles) index: VendorIndex,
}

impl VendorManifest {
    /// Parses a vendor index JSON, returning `Ok(None)` for non-vendor JSON
    /// files (such as `blacklist.json`) that carry no string `"name"`.
    pub fn parse_optional(
        id: impl Into<String>,
        index_json: &[u8],
    ) -> Result<Option<Self>, crate::SliceError> {
        let value: serde_json::Value = serde_json::from_slice(crate::profiles::without_utf8_bom(
            index_json,
        ))
        .map_err(|error| {
            crate::SliceError::InvalidInput(format!("invalid vendor index JSON: {error}"))
        })?;
        if value
            .get("name")
            .and_then(serde_json::Value::as_str)
            .is_none()
        {
            return Ok(None);
        }
        let index: VendorIndex = serde_json::from_value(value).map_err(|error| {
            crate::SliceError::InvalidInput(format!("invalid vendor index JSON: {error}"))
        })?;
        Ok(Some(Self {
            id: id.into(),
            index,
        }))
    }

    /// Parses a required vendor index JSON (fails if `"name"` or any entry's
    /// `sub_path` is missing).
    pub fn parse(id: impl Into<String>, index_json: &[u8]) -> Result<Self, crate::SliceError> {
        let index: VendorIndex = serde_json::from_slice(crate::profiles::without_utf8_bom(
            index_json,
        ))
        .map_err(|error| {
            crate::SliceError::InvalidInput(format!("invalid vendor index JSON: {error}"))
        })?;
        Ok(Self {
            id: id.into(),
            index,
        })
    }

    pub fn id(&self) -> &str {
        &self.id
    }

    pub fn sub_paths(&self) -> impl Iterator<Item = &str> {
        self.index
            .machine_model_list
            .iter()
            .map(|entry| entry.sub_path.as_str())
            .chain(
                self.index
                    .machine_list
                    .iter()
                    .chain(&self.index.process_list)
                    .chain(&self.index.filament_list)
                    .map(|entry| entry.sub_path.as_str()),
            )
    }
}

/// Ownership scope referenced by a preset's `inherits` link
/// (`PresetBundle.cpp:614-688`).
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PresetInheritanceSource {
    User,
    System,
}

/// Inspects a preset JSON file's `inherits` and `from` metadata without
/// materializing the full option map.
pub fn preset_inheritance_source(
    json: &str,
) -> Result<Option<PresetInheritanceSource>, crate::SliceError> {
    #[derive(Deserialize)]
    struct Header {
        #[serde(default)]
        inherits: Option<serde_json::Value>,
        #[serde(default, deserialize_with = "present_from")]
        from: Option<serde_json::Value>,
    }
    fn present_from<'de, D: Deserializer<'de>>(
        deserializer: D,
    ) -> Result<Option<serde_json::Value>, D::Error> {
        // An explicit lowercase key takes precedence even when null.
        serde_json::Value::deserialize(deserializer).map(Some)
    }
    let invalid_json =
        |error| crate::SliceError::InvalidInput(format!("invalid preset JSON: {error}"));
    let header: Header = serde_json::from_str(json).map_err(invalid_json)?;
    if header
        .inherits
        .as_ref()
        .and_then(serde_json::Value::as_str)
        .is_none_or(str::is_empty)
    {
        return Ok(None);
    }
    if let Some(from) = header.from {
        return Ok(match from.as_str() {
            Some("user" | "User") => Some(PresetInheritanceSource::User),
            Some("system") => Some(PresetInheritanceSource::System),
            _ => None,
        });
    }
    if !json.trim_start().starts_with('{') {
        return Ok(None);
    }
    serde_json::Deserializer::from_str(json)
        .deserialize_map(UserFromVariant)
        .map_err(invalid_json)
}

struct UserFromVariant;

impl<'de> Visitor<'de> for UserFromVariant {
    type Value = Option<PresetInheritanceSource>;

    fn expecting(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str("a preset object")
    }

    fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Self::Value, A::Error> {
        // Config.cpp:965–966 matches `from` without ASCII case. This fallback
        // selects the user bundle for a lone spelling of the user marker.
        let mut variant = None;
        while let Some(key) = map.next_key::<String>()? {
            if !key.eq_ignore_ascii_case("from") {
                map.next_value::<IgnoredAny>()?;
            } else if variant.is_some() {
                map.next_value::<IgnoredAny>()?;
                variant = Some(false);
            } else {
                let from: serde_json::Value = map.next_value()?;
                variant = Some(matches!(from.as_str(), Some("user" | "User")));
            }
        }
        Ok(variant
            .unwrap_or_default()
            .then_some(PresetInheritanceSource::User))
    }
}

impl ProfileDocument {
    pub(super) fn from_vendor_json(bytes: &[u8]) -> serde_json::Result<Self> {
        let bytes = crate::profiles::without_utf8_bom(bytes);
        let mut input = serde_json::Deserializer::from_slice(bytes);
        let mut document = input.deserialize_map(VendorProfileVisitor)?;
        input.end()?;
        // PresetBundle.cpp:8434 enables the guarded arms in Config.cpp:974–978.
        let include_key = sole_variant(document.fields.keys(), "include");
        let instantiation_key = sole_variant(document.fields.keys(), "instantiation");
        if include_key.is_none() && instantiation_key.is_none() {
            return Ok(document);
        }
        let exact: VendorExactKeys = serde_json::from_slice(bytes)?;
        if let Some(key) = include_key.filter(|_| !exact.include) {
            let value = document.fields.remove(&key).unwrap();
            document.includes = deserialize_includes(serde_json::to_value(value)?)?;
        }
        if let Some(key) = instantiation_key.filter(|_| !exact.instantiation) {
            let value = document.fields.remove(&key).unwrap();
            document.instantiation = serde_json::from_value(serde_json::to_value(value)?)?;
        }
        Ok(document)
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

struct VendorProfileVisitor;

impl<'de> Visitor<'de> for VendorProfileVisitor {
    type Value = ProfileDocument;

    fn expecting(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str("a vendor profile object")
    }

    fn visit_map<A: MapAccess<'de>>(self, map: A) -> Result<Self::Value, A::Error> {
        ProfileDocument::deserialize(MapAccessDeserializer::new(VendorMetadataKeys {
            map,
            fields: Default::default(),
            pending_value: None,
        }))
    }
}

const VENDOR_COLLISION_KEYS: [&str; 2] = ["name", "inherits"];

#[derive(Default)]
struct VendorSpelling {
    winner: Option<(String, serde_json::Value)>,
    duplicate_exact: bool,
}

struct VendorMetadataKeys<A> {
    map: A,
    fields: [VendorSpelling; VENDOR_COLLISION_KEYS.len()],
    pending_value: Option<serde_json::Value>,
}

impl<'de, A: MapAccess<'de>> MapAccess<'de> for VendorMetadataKeys<A> {
    type Error = A::Error;

    fn next_key_seed<K: DeserializeSeed<'de>>(
        &mut self,
        seed: K,
    ) -> Result<Option<K::Value>, A::Error> {
        while let Some(key) = self.map.next_key::<String>()? {
            let Some(index) = VENDOR_COLLISION_KEYS
                .iter()
                .position(|canonical| key.eq_ignore_ascii_case(canonical))
            else {
                return seed.deserialize(key.into_deserializer()).map(Some);
            };
            let canonical = VENDOR_COLLISION_KEYS[index];
            let field = &mut self.fields[index];
            // Config.cpp:940–951,974–975 keeps the first spelling in std::map order.
            let winner = field.winner.as_ref().map(|(key, _)| key.as_str());
            if winner.is_some_and(|winner| key.as_str() > winner) {
                self.map.next_value::<IgnoredAny>()?;
                continue;
            }
            field.duplicate_exact |= key == canonical && winner == Some(canonical);
            field.winner = Some((key, self.map.next_value()?));
        }
        for (canonical, field) in VENDOR_COLLISION_KEYS.into_iter().zip(&mut self.fields) {
            let Some((key, value)) = field.winner.take() else {
                continue;
            };
            if field.duplicate_exact && key == canonical {
                return Err(A::Error::duplicate_field(canonical));
            }
            self.pending_value = Some(value);
            return seed.deserialize(canonical.into_deserializer()).map(Some);
        }
        Ok(None)
    }

    fn next_value_seed<V: DeserializeSeed<'de>>(&mut self, seed: V) -> Result<V::Value, A::Error> {
        if let Some(value) = self.pending_value.take() {
            return seed.deserialize(value).map_err(A::Error::custom);
        }
        self.map.next_value_seed(seed)
    }
}

fn sole_variant<'a>(keys: impl Iterator<Item = &'a String>, canonical: &str) -> Option<String> {
    let mut variants = keys.filter(|key| key.eq_ignore_ascii_case(canonical));
    let key = variants.next()?;
    variants.next().is_none().then(|| key.clone())
}

#[derive(Deserialize)]
struct VendorExactKeys {
    #[serde(default, deserialize_with = "key_present")]
    include: bool,
    #[serde(default, deserialize_with = "key_present")]
    instantiation: bool,
}

// An explicit lowercase key takes precedence even if its value is null or empty.
fn key_present<'de, D: serde::Deserializer<'de>>(deserializer: D) -> Result<bool, D::Error> {
    serde::de::IgnoredAny::deserialize(deserializer)?;
    Ok(true)
}
