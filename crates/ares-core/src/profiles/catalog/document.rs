pub(super) mod cache;
mod child;
mod source;

pub(in crate::profiles) use source::fold_inherited_from;
pub use source::{PresetInheritanceSource, preset_inheritance_source};

use std::collections::BTreeMap;

use serde::{Deserialize, Deserializer, de::value::MapDeserializer};
use serde_json::Value;

pub(in crate::profiles) use child::ProfileDocument;
use child::RawProfileDocument;

#[derive(Deserialize)]
pub(in crate::profiles) struct CatalogInput {
    pub vendors: Vec<VendorInput>,
    pub imports: Vec<ImportedProfiles>,
}

#[derive(Clone)]
pub(in crate::profiles) struct VendorInput {
    /// `VendorProfile::id`, the vendor index file stem that keys `PresetBundle::vendors`
    /// (`PresetBundle.cpp:7951-7962`).
    pub id: String,
    pub index: VendorIndex,
    pub files: BTreeMap<String, ProfileDocument>,
}

impl<'de> Deserialize<'de> for VendorInput {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        #[derive(Deserialize)]
        struct Envelope {
            id: String,
            index: VendorIndex,
            files: BTreeMap<String, RawProfileDocument>,
        }

        let Envelope { id, index, files } = Envelope::deserialize(deserializer)?;
        let names = index.preset_row_names();
        let files = files
            .into_iter()
            .map(|(path, document)| {
                let name = names.get(path.as_str()).copied();
                Ok((path, document.bind(name)?))
            })
            .collect::<Result<_, D::Error>>()?;
        Ok(Self { id, index, files })
    }
}

#[derive(Clone, Deserialize)]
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

#[derive(Clone, Deserialize)]
pub(in crate::profiles) struct VendorEntry {
    pub sub_path: String,
    #[serde(flatten)]
    metadata: BTreeMap<String, Value>,
}

impl VendorEntry {
    pub(super) fn row_name(&self) -> Option<&str> {
        self.metadata
            .iter()
            .rev()
            .filter(|(key, _)| key.eq_ignore_ascii_case("name"))
            .find_map(|(_, value)| value.as_str())
            .filter(|name| !name.is_empty())
    }
}

impl VendorIndex {
    pub(super) fn preset_row_names(&self) -> BTreeMap<&str, &str> {
        self.machine_list
            .iter()
            .chain(&self.process_list)
            .chain(&self.filament_list)
            .filter(|entry| !entry.sub_path.is_empty())
            .filter_map(|entry| Some((entry.sub_path.as_str(), entry.row_name()?)))
            .collect()
    }
}

/// `machine_model_list` entry: `name` is the model id
/// (`PresetBundle.cpp:4718`, `model.id = machine_model.first`).
#[derive(Clone, Deserialize)]
pub(in crate::profiles) struct VendorModelEntry {
    pub name: String,
    pub sub_path: String,
}

#[derive(Deserialize)]
pub(super) struct ImportedProfiles {
    pub profiles: Vec<ProfileDocument>,
}

pub(in crate::profiles) fn last_wins_object(
    json: impl AsRef<[u8]>,
) -> serde_json::Result<BTreeMap<String, Value>> {
    serde_json::from_slice(json.as_ref())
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

fn decode_explicit_vendor_index(
    vendor: &str,
    fields: BTreeMap<String, Value>,
) -> Result<VendorIndex, crate::SliceError> {
    const SCALARS: [&str; 4] = ["version", "url", "description", "name"];
    let mut canonical = BTreeMap::new();
    // PresetBundle.cpp:8232–8261 validates each surviving scalar spelling in key order.
    for (spelling, value) in fields {
        let Some(key) = SCALARS
            .into_iter()
            .find(|key| spelling.eq_ignore_ascii_case(key))
        else {
            canonical.insert(spelling, value);
            continue;
        };
        if key == "description" {
            // Native only logs this value and accepts any JSON type.
            continue;
        }
        let text = value.as_str().ok_or_else(|| {
            crate::SliceError::InvalidPresetFile(crate::PresetFileFailure::Message(format!(
                "vendor index {spelling} must be a string"
            )))
        })?;
        if key == "version" && crate::project::preset_version::parse(text).is_none() {
            return Err(crate::SliceError::VendorVersionInvalid {
                vendor: vendor.to_owned(),
                version: text.to_owned(),
            });
        }
        if key != "url" {
            canonical.insert(key.to_owned(), value);
        }
    }
    canonical
        .entry("name".to_owned())
        .or_insert_with(|| Value::String(String::new()));
    decode_vendor_index(canonical).map_err(invalid_vendor_index)
}

fn decode_vendor_index(mut fields: BTreeMap<String, Value>) -> serde_json::Result<VendorIndex> {
    // PresetBundle.cpp:8262–8277 appends each distinct matching list in parsed key order.
    for key in [
        "machine_model_list",
        "process_list",
        "filament_list",
        "machine_list",
    ] {
        let mut rows = Vec::new();
        for (_, list) in fields.extract_if(.., |spelling, _| spelling.eq_ignore_ascii_case(key)) {
            rows.extend(Vec::<Value>::deserialize(list)?);
        }
        if !rows.is_empty() {
            rows.iter_mut().for_each(fold_vendor_index_entry);
            fields.insert(key.to_owned(), Value::Array(rows));
        }
    }
    VendorIndex::deserialize(MapDeserializer::new(fields.into_iter()))
}

fn fold_vendor_index_entry(value: &mut Value) {
    let Some(fields) = value.as_object_mut() else {
        return;
    };
    // PresetBundle.cpp:8197–8217 assigns each matching string in parsed key order.
    for key in ["name", "sub_path"] {
        let replacement = fields
            .iter()
            .filter(|(spelling, value)| spelling.eq_ignore_ascii_case(key) && value.is_string())
            .max_by(|(left, _), (right, _)| left.cmp(right))
            .filter(|(spelling, _)| spelling.as_str() != key)
            .map(|(_, value)| value.clone());
        if let Some(value) = replacement {
            fields.insert(key.to_owned(), value);
        }
    }
}

fn invalid_vendor_index(error: serde_json::Error) -> crate::SliceError {
    crate::SliceError::InvalidInput(format!("invalid vendor index JSON: {error}"))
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
        let value = serde_json::from_slice(crate::profiles::without_utf8_bom(index_json))
            .map_err(invalid_vendor_index)?;
        let Value::Object(fields) = value else {
            return Ok(None);
        };
        if fields.get("name").and_then(Value::as_str).is_none() {
            return Ok(None);
        }
        let index =
            decode_vendor_index(fields.into_iter().collect()).map_err(invalid_vendor_index)?;
        Ok(Some(Self {
            id: id.into(),
            index,
        }))
    }

    /// Parses an explicit vendor index JSON with optional root metadata.
    pub fn parse(id: impl Into<String>, index_json: &[u8]) -> Result<Self, crate::SliceError> {
        let id = id.into();
        let fields = last_wins_object(crate::profiles::without_utf8_bom(index_json))
            .map_err(invalid_vendor_index)?;
        let index = decode_explicit_vendor_index(&id, fields)?;
        Ok(Self { id, index })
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

impl ProfileDocument {
    pub(super) fn from_vendor_json(
        bytes: &[u8],
        row_name: Option<&str>,
    ) -> serde_json::Result<Self> {
        // Config.cpp:932–941 parses the object before folding metadata. Identical
        // keys take their last value, then bytewise order selects the first spelling.
        let mut fields: BTreeMap<String, serde_json::Value> =
            serde_json::from_slice(crate::profiles::without_utf8_bom(bytes))?;
        let mut metadata = [const { None }; VENDOR_COLLISION_KEYS.len()];
        fields.retain(|key, value| {
            let Some(index) = VENDOR_COLLISION_KEYS
                .iter()
                .position(|canonical| key.eq_ignore_ascii_case(canonical))
            else {
                return true;
            };
            metadata[index].get_or_insert_with(|| std::mem::take(value));
            false
        });
        fields.extend(
            VENDOR_COLLISION_KEYS
                .into_iter()
                .zip(metadata)
                .filter_map(|(key, value)| value.map(|value| (key.to_owned(), value))),
        );
        RawProfileDocument::deserialize(MapDeserializer::<_, serde_json::Error>::new(
            fields.into_iter(),
        ))?
        .bind(row_name)
    }
}

// PresetBundle.cpp:8434 enables the guarded arms for inherits and include.
const VENDOR_COLLISION_KEYS: [&str; 4] = ["name", "inherits", "include", "instantiation"];
