use std::collections::BTreeMap;

use serde::{Deserialize, Deserializer, de::Error as _};

use crate::options::{ObjectOptionOverrides, RegionOptionOverrides};
use crate::{ConfigSubstitution, SliceError, Transform3d};

mod object_metadata;
pub(crate) mod parametric;
mod part_metadata;
use super::xml::{XmlRole, deserialize_xml};
pub(crate) use parametric::{EmbossShape, TextConfiguration};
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
    Object(Box<ObjectSettings>),
    #[serde(rename = "plate")]
    Plate(Box<PlateSettings>),
    #[serde(rename = "assemble")]
    Assemble(AssembleSettings),
    #[serde(other)]
    Other,
}

// `bbs_3mf.cpp:4488-5040` parses `<object>`, `<plate>`, and `<assemble>`
// children of `<config>` in arbitrary order and merges `<assemble_item>`s.
impl<'de> Deserialize<'de> for ModelSettings {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        let wire = ModelSettingsWire::deserialize(deserializer)?;
        let mut settings = Self::default();
        let mut plates = BTreeMap::new();
        for child in wire.children {
            match child {
                ConfigChild::Object(object) => settings.objects.push(*object),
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
    let text = value.trim_ascii_start();
    let sign = number_sign_len(text);
    let end = sign + decimal_digits(&text[sign..]);
    if end == sign {
        return 0;
    }
    text[..end].parse().unwrap_or_default()
}

impl ModelSettings {
    pub(crate) fn parse(
        input: &[u8],
        svg_files: &BTreeMap<String, Vec<u8>>,
    ) -> Result<Self, SliceError> {
        let decoded = crate::project::xml::decode_xml_bytes(input).map_err(|error| {
            SliceError::InvalidInput(format!("invalid project model settings XML: {error}"))
        })?;
        let mut settings: Self = deserialize_xml(decoded.as_ref(), XmlRole::ModelSettings)?;
        let payloads = parametric::parse(decoded.as_ref())?;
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
    #[serde(rename = "@id")]
    id: u32,
    #[serde(rename = "@auto_drop")]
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
    Part(Box<PartSettings>),
    #[serde(other)]
    Other,
}

impl<'de> Deserialize<'de> for ObjectSettings {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        let ObjectSettingsWire {
            id,
            auto_drop,
            children,
        } = ObjectSettingsWire::deserialize(deserializer)?;
        let mut metadata = Vec::new();
        let mut parts = Vec::new();
        for child in children {
            match child {
                ObjectChild::Metadata(ObjectMetadataWire {
                    key: Some(key),
                    value,
                }) if !key.is_empty() => {
                    let value = value.ok_or_else(|| D::Error::missing_field("@value"))?;
                    metadata.push(Metadata { key, value });
                }
                ObjectChild::Part(part) => parts.push(*part),
                ObjectChild::Metadata(_) | ObjectChild::Other => {}
            }
        }
        Self::from_ordered_metadata(id, auto_drop, metadata, parts).map_err(D::Error::custom)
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

#[derive(Clone, Debug, Deserialize, PartialEq)]
pub(crate) struct Metadata {
    #[serde(rename = "@key")]
    pub key: String,
    #[serde(rename = "@value")]
    pub value: String,
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
#[serde(default)]
pub(crate) struct MeshStatistics {
    #[serde(rename = "@edges_fixed")]
    pub edges_fixed: u32,
    #[serde(rename = "@degenerate_facets")]
    pub degenerate_facets: u32,
    #[serde(rename = "@facets_removed")]
    pub facets_removed: u32,
    #[serde(rename = "@facets_reversed")]
    pub facets_reversed: u32,
    #[serde(rename = "@backwards_edges")]
    pub backwards_edges: u32,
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
                PlateChild::Metadata(metadata) => {
                    plate.metadata.push(decode_plate_metadata(metadata))
                }
                PlateChild::ModelInstance(instance) => plate.model_instances.push(instance),
                PlateChild::Other => {}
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
    #[serde(rename = "@object_id", default, deserialize_with = "assemble_id")]
    pub object_id: i32,
    #[serde(rename = "@instance_id", default, deserialize_with = "assemble_id")]
    pub instance_id: i32,
    #[serde(rename = "@transform", default)]
    transform: String,
    #[serde(rename = "@offset", default)]
    offset: String,
}

impl AssembleItem {
    pub(super) fn state(&self) -> (Transform3d, [f64; 3]) {
        let transform = assemble_values(&self.transform)
            .map_or(Transform3d::IDENTITY, Transform3d::from_3mf_values);
        (transform, assemble_values(&self.offset).unwrap_or_default())
    }
}

// bbs_3mf.cpp:552–558 uses an optionally signed integer prefix with no whitespace skipper.
fn assemble_id<'de, D: Deserializer<'de>>(deserializer: D) -> Result<i32, D::Error> {
    let text = String::deserialize(deserializer)?;
    let sign = number_sign_len(&text);
    let end = sign + decimal_digits(&text[sign..]);
    Ok(text[..end].parse().unwrap_or_default())
}

fn assemble_values<const N: usize>(text: &str) -> Option<[f64; N]> {
    // bbs_3mf.cpp:637–682 compresses runs of spaces but keeps empty edge tokens.
    let mut tokens = text
        .starts_with(' ')
        .then_some("")
        .into_iter()
        .chain(text.split(' ').filter(|token| !token.is_empty()))
        .chain(text.ends_with(' ').then_some(""));
    let mut values = [0.0; N];
    for value in &mut values {
        *value = assemble_number(tokens.next()?);
    }
    tokens.next().is_none().then_some(values)
}

fn assemble_number(token: &str) -> f64 {
    let token = token.trim_ascii_start();
    if let Ok(value) = token.parse() {
        return value;
    }
    let sign = number_sign_len(token);
    if let Some(prefix) = token.get(sign..sign + 3)
        && (prefix.eq_ignore_ascii_case("inf") || prefix.eq_ignore_ascii_case("nan"))
    {
        return token[..sign + 3].parse().unwrap_or_default();
    }
    // atof accepts a decimal prefix and leaves an incomplete exponent unread.
    let mut end = sign + decimal_digits(&token[sign..]);
    if let Some(fraction) = token[end..].strip_prefix('.') {
        end += 1 + decimal_digits(fraction);
    }
    if let Some(exponent) = token[end..].strip_prefix(['e', 'E']) {
        let exponent_sign = number_sign_len(exponent);
        let digits = decimal_digits(&exponent[exponent_sign..]);
        if digits != 0 {
            end += 1 + exponent_sign + digits;
        }
    }
    token[..end].parse().unwrap_or_default()
}

fn number_sign_len(token: &str) -> usize {
    usize::from(token.starts_with(['-', '+']))
}

fn decimal_digits(token: &str) -> usize {
    token.bytes().take_while(u8::is_ascii_digit).count()
}
