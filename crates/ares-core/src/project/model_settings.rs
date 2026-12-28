use std::collections::BTreeMap;

use serde::{Deserialize, Deserializer};

use crate::options::{ObjectOptionOverrides, RegionOptionOverrides};
use crate::{ConfigSubstitution, SliceError, Transform3d};

mod object_metadata;
pub(crate) mod parametric;
mod part_metadata;
use super::numeric::atoi;
use super::official_attributes::{
    deserialize_i32, deserialize_optional_bool_text, deserialize_string, deserialize_u32,
    offset_from_3mf_specs_string, transform_from_3mf_specs_string,
};
use super::xml::{XmlRole, deserialize_xml};
pub(crate) use parametric::{EmbossShape, TextConfiguration};
use part_metadata::PartSettingsWire;
pub(super) use part_metadata::SourceProvenance;

// bbs_3mf.cpp:430: dormant config keys of a precise-seam volume.
pub(super) const PRECISE_SEAM_CONFIG_PREFIX: &str = "precise_seam_config:";

fn is_part_structural_metadata(key: &str) -> bool {
    matches!(
        key,
        "name"
            | "precise_seam_type"
            | "volume_type"
            | "part_type"
            | "matrix"
            | "mesh_shared"
            | "source_file"
            | "source_object_id"
            | "source_volume_id"
            | "source_offset_x"
            | "source_offset_y"
            | "source_offset_z"
            | "source_in_inches"
            | "source_in_meters"
    )
}

#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct ModelSettings {
    pub objects: Vec<ObjectSettings>,
    pub plates: Vec<PlateSettings>,
    pub assemble: Option<AssembleSettings>,
}

#[derive(Deserialize)]
#[serde(rename = "config")]
struct ModelSettingsWire {
    #[serde(rename = "$value", default)]
    children: Vec<ConfigChild>,
}

#[derive(Deserialize)]
enum ConfigChild {
    #[serde(rename = "object")]
    Object(Box<ObjectSettingsWire>),
    #[serde(rename = "plate")]
    Plate(Box<PlateSettings>),
    #[serde(rename = "assemble")]
    Assemble(AssembleSettings),
    #[serde(other)]
    Other,
}

impl ModelSettings {
    // `bbs_3mf.cpp:4488-5040` parses `<object>`, `<plate>`, and `<assemble>`
    // children of `<config>` in arbitrary order and merges `<assemble_item>`s.
    fn from_wire(wire: ModelSettingsWire) -> Result<Self, SliceError> {
        let mut settings = Self::default();
        let mut plates = BTreeMap::new();
        for child in wire.children {
            match child {
                ConfigChild::Object(object) => settings.objects.push(object.into_settings()?),
                // `bbs_3mf.cpp:4969`: `m_plater_data.emplace(plate_index, plate)` keeps
                // the first `<plate>` for a duplicate `plater_id` in ascending ID order.
                ConfigChild::Plate(plate) => {
                    plates.entry(plate_id(&plate)).or_insert(*plate);
                }
                ConfigChild::Assemble(assemble) => match &mut settings.assemble {
                    Some(existing) => existing.items.extend(assemble.items),
                    None => settings.assemble = Some(assemble),
                },
                ConfigChild::Other => {}
            }
        }
        settings.plates = plates.into_values().collect();
        Ok(settings)
    }
}

/// `bbs_3mf.hpp:87`, `bbs_3mf.cpp:4630-4633`: default `-1`, otherwise C `atoi(value)`.
pub(crate) fn plate_id(plate: &PlateSettings) -> i32 {
    let Some(value) = plate
        .metadata
        .iter()
        .rfind(|entry| entry.key == "plater_id")
        .map(|entry| entry.value.as_str())
    else {
        return -1;
    };
    atoi(value)
}

impl ModelSettings {
    pub(crate) fn parse(
        input: &[u8],
        svg_files: &BTreeMap<String, Vec<u8>>,
    ) -> Result<Self, SliceError> {
        let normalized = crate::project::xml::normalize_xml(input, XmlRole::ModelSettings)?;
        let wire: ModelSettingsWire = deserialize_xml(input, XmlRole::ModelSettings)?;
        let mut settings = Self::from_wire(wire)?;
        let mut ids = std::collections::BTreeSet::new();
        if settings.objects.iter().any(|object| !ids.insert(object.id)) {
            return Err(SliceError::InvalidInput(
                "Duplicated object id in model_settings.config".to_owned(),
            ));
        }
        let payloads = parametric::parse(normalized.as_ref())?;
        parametric::attach(&mut settings, payloads, svg_files);
        Ok(settings)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct ObjectSettings {
    pub id: u32,
    pub auto_drop: Option<String>,
    pub name: String,
    pub module: String,
    pub overrides: ObjectOptionOverrides,
    pub region_overrides: RegionOptionOverrides,
    pub options: Vec<Metadata>,
    pub substitutions: Vec<ConfigSubstitution>,
    pub parts: Vec<PartSettings>,
}

#[derive(Deserialize)]
struct ObjectSettingsWire {
    #[serde(rename = "@id", default, deserialize_with = "deserialize_u32")]
    id: u32,
    #[serde(
        rename = "@auto_drop",
        default,
        deserialize_with = "deserialize_optional_bool_text"
    )]
    auto_drop: Option<String>,
    #[serde(rename = "$value", default)]
    children: Vec<ObjectChild>,
}

#[derive(Deserialize)]
struct ObjectMetadataWire {
    #[serde(rename = "@key")]
    key: Option<String>,
    #[serde(rename = "@value")]
    value: Option<String>,
}

#[derive(Deserialize)]
enum ObjectChild {
    #[serde(rename = "metadata")]
    Metadata(ObjectMetadataWire),
    #[serde(rename = "part")]
    Part(Box<PartSettingsWire>),
    #[serde(other)]
    Other,
}

impl ObjectSettingsWire {
    fn into_settings(self) -> Result<ObjectSettings, SliceError> {
        let mut metadata = Vec::new();
        let mut parts = Vec::new();
        for child in self.children {
            match child {
                ObjectChild::Metadata(ObjectMetadataWire {
                    key: Some(key),
                    value: Some(value),
                }) if !key.is_empty() => metadata.push(Metadata { key, value }),
                ObjectChild::Metadata(ObjectMetadataWire {
                    key: Some(key),
                    value: None,
                }) if !key.is_empty() => {
                    return Err(SliceError::InvalidInput(
                        "invalid project model settings XML: missing field `@value`".to_owned(),
                    ));
                }
                ObjectChild::Part(part) => parts.push(part.into_settings()?),
                ObjectChild::Metadata(_) | ObjectChild::Other => {}
            }
        }
        ObjectSettings::from_ordered_metadata(self.id, self.auto_drop, metadata, parts)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct PartSettings {
    pub id: u32,
    pub subtype: String,
    pub region_overrides: RegionOptionOverrides,
    pub retained_metadata: Vec<Metadata>,
    pub(super) source_provenance: SourceProvenance,
    /// Known options that `region_overrides` has no field for.
    pub other_options: Vec<Metadata>,
    pub substitutions: Vec<ConfigSubstitution>,
    // `precise_seam_config:`-prefixed entries held aside until the
    // volume's final type is known (bbs_3mf.cpp:5438-5439,5467-5478).
    pub dormant_metadata: Vec<Metadata>,
    pub mesh_stat: Option<MeshStatistics>,
    pub emboss_shape: Option<EmbossShape>,
    pub text_configuration: Option<TextConfiguration>,
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
pub(crate) struct Metadata {
    #[serde(rename = "@key", default, deserialize_with = "deserialize_string")]
    pub key: String,
    #[serde(rename = "@value", default, deserialize_with = "deserialize_string")]
    pub value: String,
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
#[serde(default)]
pub(crate) struct MeshStatistics {
    #[serde(rename = "@edges_fixed", default, deserialize_with = "deserialize_i32")]
    pub edges_fixed: i32,
    #[serde(
        rename = "@degenerate_facets",
        default,
        deserialize_with = "deserialize_i32"
    )]
    pub degenerate_facets: i32,
    #[serde(
        rename = "@facets_removed",
        default,
        deserialize_with = "deserialize_i32"
    )]
    pub facets_removed: i32,
    #[serde(
        rename = "@facets_reversed",
        default,
        deserialize_with = "deserialize_i32"
    )]
    pub facets_reversed: i32,
    #[serde(
        rename = "@backwards_edges",
        default,
        deserialize_with = "deserialize_i32"
    )]
    pub backwards_edges: i32,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct PlateSettings {
    pub metadata: Vec<Metadata>,
    pub model_instances: Vec<PlateModelInstance>,
}

#[derive(Deserialize)]
struct PlateSettingsWire {
    #[serde(rename = "$value", default)]
    children: Vec<PlateChild>,
}

#[derive(Deserialize)]
enum PlateChild {
    #[serde(rename = "metadata")]
    Metadata(Metadata),
    #[serde(rename = "model_instance")]
    ModelInstance(PlateModelInstance),
    #[serde(other)]
    Other,
}

impl<'de> Deserialize<'de> for PlateSettings {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        let wire = PlateSettingsWire::deserialize(deserializer)?;
        let mut plate = Self {
            metadata: Vec::new(),
            model_instances: Vec::new(),
        };
        for child in wire.children {
            match child {
                PlateChild::Metadata(metadata) if !metadata.key.is_empty() => {
                    plate.metadata.push(decode_plate_metadata(metadata))
                }
                PlateChild::ModelInstance(instance) => plate.model_instances.push(instance),
                PlateChild::Metadata(_) | PlateChild::Other => {}
            }
        }
        Ok(plate)
    }
}

// bbs_3mf.cpp:4635 unescapes these three entities after attribute decoding.
fn decode_plate_metadata(mut metadata: Metadata) -> Metadata {
    if metadata.key != "plater_name" || !metadata.value.contains('&') {
        return metadata;
    }
    let mut parts = metadata.value.split('&');
    let mut name = String::with_capacity(metadata.value.len());
    name.push_str(parts.next().unwrap_or_default());
    for part in parts {
        if let Some(suffix) = part.strip_prefix("lt;") {
            name.push('<');
            name.push_str(suffix);
        } else if let Some(suffix) = part.strip_prefix("gt;") {
            name.push('>');
            name.push_str(suffix);
        } else {
            name.push('&');
            name.push_str(part.strip_prefix("amp;").unwrap_or(part));
        }
    }
    metadata.value = name;
    metadata
}

#[derive(Clone, Debug, Deserialize, PartialEq)]
pub(crate) struct PlateModelInstance {
    #[serde(rename = "metadata", default)]
    pub metadata: Vec<Metadata>,
}

#[derive(Clone, Debug, Deserialize, PartialEq)]
pub(crate) struct AssembleSettings {
    #[serde(rename = "assemble_item", default)]
    pub items: Vec<AssembleItem>,
}

#[derive(Clone, Debug, Deserialize, PartialEq)]
pub(crate) struct AssembleItem {
    #[serde(rename = "@object_id", default, deserialize_with = "deserialize_i32")]
    pub object_id: i32,
    #[serde(rename = "@instance_id", default, deserialize_with = "deserialize_i32")]
    pub instance_id: i32,
    #[serde(rename = "@transform", default)]
    transform: String,
    #[serde(rename = "@offset", default)]
    offset: String,
}

impl AssembleItem {
    pub(super) fn state(&self) -> (Transform3d, [f64; 3]) {
        (
            transform_from_3mf_specs_string(&self.transform),
            offset_from_3mf_specs_string(&self.offset),
        )
    }
}
