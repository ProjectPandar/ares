use serde::{Deserialize, Deserializer};

use crate::SliceError;

use super::official_attributes::{
    deserialize_bool, deserialize_f32, deserialize_i32, deserialize_u32,
};
use super::transform::Transform3d;
use build_transform::BuildTransform;

pub(super) mod build_transform;
mod document;

#[derive(Debug, PartialEq)]
pub(crate) struct ModelDocument<B = Build> {
    pub unit: ModelUnit,
    pub required_extensions: String,
    pub metadata: Vec<ModelMetadata>,
    pub resources: Resources,
    pub build: B,
}

impl ModelDocument<Option<serde::de::IgnoredAny>> {
    pub(crate) fn into_resource_document(self) -> ModelDocument {
        // bbs_3mf.cpp ObjectImporter start/end dispatch:5612-5687 ignores build/item;
        // only the main _handle_start_item:3893-3909 creates instances.
        ModelDocument {
            unit: self.unit,
            required_extensions: self.required_extensions,
            metadata: self.metadata,
            resources: self.resources,
            build: Build { items: Vec::new() },
        }
    }
}

impl ModelDocument {
    pub(crate) fn empty() -> Self {
        Self {
            unit: ModelUnit::default(),
            required_extensions: String::new(),
            metadata: Vec::new(),
            resources: Resources::default(),
            build: Build::default(),
        }
    }
}

impl<B> ModelDocument<B> {
    pub(crate) fn inherit_metadata_names(&mut self) {
        let mut current = String::new();
        for item in &mut self.metadata {
            if item.name.is_empty() {
                item.name.clone_from(&current);
            } else {
                current.clone_from(&item.name);
            }
        }
    }

    pub(crate) fn validate(&self) -> Result<(), SliceError> {
        for object in &self.resources.objects {
            if let Some(mesh) = &object.mesh {
                mesh.validate_vertices(self.unit.millimeter_factor())?;
            }
        }
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) enum ModelUnit {
    Micron,
    #[default]
    Millimeter,
    Centimeter,
    Inch,
    Foot,
    Meter,
}

impl<'de> Deserialize<'de> for ModelUnit {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let text = String::deserialize(deserializer)?;
        Ok(match text.as_str() {
            "micron" => Self::Micron,
            "centimeter" => Self::Centimeter,
            "inch" => Self::Inch,
            "foot" => Self::Foot,
            "meter" => Self::Meter,
            _ => Self::Millimeter,
        })
    }
}

impl ModelUnit {
    pub(crate) const fn millimeter_factor(self) -> f32 {
        match self {
            Self::Micron => 0.001,
            Self::Millimeter => 1.0,
            Self::Centimeter => 10.0,
            Self::Inch => 25.4,
            Self::Foot => 304.8,
            Self::Meter => 1_000.0,
        }
    }
}

#[derive(Clone, Debug, Deserialize, PartialEq)]
pub(crate) struct ModelMetadata {
    #[serde(rename = "@name", default)]
    pub name: String,
    #[serde(
        rename = "$text",
        default,
        deserialize_with = "deserialize_metadata_text"
    )]
    pub value: String,
}

fn deserialize_metadata_text<'de, D>(deserializer: D) -> Result<String, D::Error>
where
    D: Deserializer<'de>,
{
    let value = String::deserialize(deserializer)?;
    let Some(mut rest) = value.strip_prefix('\u{E000}') else {
        return Ok(value);
    };
    let mut decoded = String::with_capacity(rest.chars().count());
    while let Some(character) = rest.chars().next() {
        rest = &rest[character.len_utf8()..];
        decoded.push(match character {
            '\u{E001}' => ' ',
            '\u{E002}' => '\t',
            '\u{E003}' => '\n',
            '\u{E004}' => '\r',
            _ => return Ok(value),
        });
    }
    Ok(decoded)
}

#[derive(Debug, Default, Deserialize, PartialEq)]
pub(crate) struct Resources {
    #[serde(rename = "colorgroup", default)]
    pub color_groups: Vec<MaterialColorGroup>,
    #[serde(rename = "object", default)]
    pub objects: Vec<ModelObject>,
}

impl Resources {
    pub(super) fn merge(&mut self, other: Self) {
        self.color_groups.extend(other.color_groups);
        self.objects.extend(other.objects);
    }
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
pub(crate) struct MetadataGroup {
    #[serde(rename = "metadata", default)]
    pub metadata: Vec<ModelMetadata>,
}

#[derive(Debug, Deserialize, PartialEq)]
pub(crate) struct MaterialColorGroup {
    #[serde(rename = "@id", default, deserialize_with = "deserialize_i32")]
    pub id: i32,
    #[serde(rename = "color", default)]
    pub colors: Vec<MaterialColor>,
}

#[derive(Debug, Deserialize, PartialEq)]
pub(crate) struct MaterialColor {
    #[serde(rename = "@color", default)]
    pub color: String,
}

#[derive(Debug, Deserialize, PartialEq)]
pub(crate) struct ModelObject {
    #[serde(rename = "@id", default, deserialize_with = "deserialize_u32")]
    pub id: u32,
    #[serde(rename = "@name", default)]
    pub name: String,
    #[serde(rename = "@pid", default, deserialize_with = "deserialize_i32")]
    pub pid: i32,
    #[serde(rename = "@type", default)]
    pub object_type: ModelObjectType,
    pub mesh: Option<Mesh>,
    pub components: Option<Components>,
    #[serde(rename = "metadatagroup", default)]
    pub metadata_groups: Vec<MetadataGroup>,
}

#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq)]
#[serde(rename_all = "lowercase")]
pub(crate) enum ModelObjectType {
    #[default]
    #[serde(alias = "")]
    Model,
    Other,
}

#[derive(Debug, Default, Deserialize, PartialEq)]
pub(crate) struct Mesh {
    #[serde(default)]
    pub vertices: Vertices,
    #[serde(default)]
    pub triangles: Triangles,
}

impl Mesh {
    pub(crate) fn validate_vertices(&self, millimeter_factor: f32) -> Result<(), SliceError> {
        if self.vertices.vertices.is_empty() || self.triangles.triangles.is_empty() {
            return Ok(());
        }
        if self
            .vertices
            .vertices
            .iter()
            .flat_map(|vertex| [vertex.x, vertex.y, vertex.z])
            .any(|component| !component.is_finite() || !(component * millimeter_factor).is_finite())
        {
            return Err(SliceError::InvalidInput(
                "project mesh vertices must be finite".to_owned(),
            ));
        }
        Ok(())
    }

    pub(crate) fn validate_indices(&self) -> Result<(), SliceError> {
        let vertex_count = self.vertices.vertices.len();
        if self.triangles.triangles.iter().any(|triangle| {
            [triangle.v1, triangle.v2, triangle.v3]
                .into_iter()
                .any(|index| usize::try_from(index).map_or(true, |index| index >= vertex_count))
        }) {
            return Err(SliceError::model_read(SliceError::InvalidInput(
                "project mesh triangle references a missing vertex".to_owned(),
            )));
        }
        Ok(())
    }
}

#[derive(Debug, Default, Deserialize, PartialEq)]
pub(crate) struct Vertices {
    #[serde(rename = "vertex", default)]
    pub vertices: Vec<Vertex>,
}

// bbs_3mf.cpp:3772-3782 / :5485-5495: missing x/y/z read as zero (bbs_get_attribute_value_float).
#[derive(Debug, Deserialize, PartialEq)]
pub(crate) struct Vertex {
    #[serde(rename = "@x", default, deserialize_with = "deserialize_f32")]
    pub x: f32,
    #[serde(rename = "@y", default, deserialize_with = "deserialize_f32")]
    pub y: f32,
    #[serde(rename = "@z", default, deserialize_with = "deserialize_f32")]
    pub z: f32,
}

#[derive(Debug, Default, Deserialize, PartialEq)]
pub(crate) struct Triangles {
    #[serde(rename = "triangle", default)]
    pub triangles: Vec<Triangle>,
}

// bbs_3mf.cpp:508-514 / :3813-3819 / :5526-5532: absent triangle indices read as zero.
#[derive(Debug, Deserialize, PartialEq)]
pub(crate) struct Triangle {
    #[serde(rename = "@v1", default, deserialize_with = "deserialize_u32")]
    pub v1: u32,
    #[serde(rename = "@v2", default, deserialize_with = "deserialize_u32")]
    pub v2: u32,
    #[serde(rename = "@v3", default, deserialize_with = "deserialize_u32")]
    pub v3: u32,
    #[serde(rename = "@paint_supports", default)]
    pub paint_supports: super::facets_annotation::TriangleCodes,
    #[serde(rename = "@paint_color", default)]
    pub paint_color: super::facets_annotation::TriangleCodes,
    #[serde(rename = "@paint_fuzzy_skin", default)]
    pub paint_fuzzy_skin: super::facets_annotation::TriangleCodes,
    #[serde(rename = "@paint_seam", default)]
    pub paint_seam:
        super::facets_annotation::TriangleCodes<{ super::facets_annotation::SELECTOR_MAX_STATE }>,
    #[serde(rename = "@paint_texture_0", default)]
    pub paint_texture_0: super::facets_annotation::TriangleCodes,
    #[serde(rename = "@paint_texture_1", default)]
    pub paint_texture_1: super::facets_annotation::TriangleCodes,
    #[serde(rename = "@paint_texture_2", default)]
    pub paint_texture_2: super::facets_annotation::TriangleCodes,
    #[serde(rename = "@paint_texture_3", default)]
    pub paint_texture_3: super::facets_annotation::TriangleCodes,
    #[serde(rename = "@paint_texture_4", default)]
    pub paint_texture_4: super::facets_annotation::TriangleCodes,
    #[serde(rename = "@paint_texture_5", default)]
    pub paint_texture_5: super::facets_annotation::TriangleCodes,
    #[serde(rename = "@paint_texture_6", default)]
    pub paint_texture_6: super::facets_annotation::TriangleCodes,
    #[serde(rename = "@paint_texture_7", default)]
    pub paint_texture_7: super::facets_annotation::TriangleCodes,
    #[serde(rename = "@face_property", default)]
    pub face_property: Box<str>,
}

#[derive(Debug, Deserialize, PartialEq)]
pub(crate) struct Components {
    #[serde(rename = "component", default)]
    pub components: Vec<Component>,
}

#[derive(Debug, Deserialize, PartialEq)]
pub(crate) struct Component {
    #[serde(rename = "@xml:path", default)]
    pub path: Option<String>,
    #[serde(rename = "@objectid", default, deserialize_with = "deserialize_u32")]
    pub object_id: u32,
    #[serde(
        rename = "@transform",
        default,
        deserialize_with = "deserialize_optional_component_transform"
    )]
    pub transform: Transform3d,
}

#[derive(Debug, Deserialize, PartialEq)]
#[serde(bound(deserialize = "T: BuildTransform"))]
pub(crate) struct Build<T = Transform3d> {
    #[serde(rename = "item", default)]
    pub items: Vec<BuildItem<T>>,
}

impl<T> Default for Build<T> {
    fn default() -> Self {
        Self { items: Vec::new() }
    }
}

#[derive(Debug, Deserialize, PartialEq)]
#[serde(bound(deserialize = "T: BuildTransform"))]
pub(crate) struct BuildItem<T> {
    #[serde(rename = "@xml:path", default)]
    pub path: Option<String>,
    #[serde(rename = "@objectid", default, deserialize_with = "deserialize_u32")]
    pub object_id: u32,
    #[serde(
        rename = "@transform",
        default,
        deserialize_with = "deserialize_optional_build_transform"
    )]
    pub transform: T,
    #[serde(
        rename = "@printable",
        default = "default_true",
        deserialize_with = "deserialize_bool"
    )]
    pub printable: bool,
    #[serde(
        rename = "@auto_drop",
        default = "default_true",
        deserialize_with = "deserialize_bool"
    )]
    pub auto_drop: bool,
    #[serde(rename = "metadatagroup", default)]
    pub metadata_groups: Vec<MetadataGroup>,
}

fn default_true() -> bool {
    true
}

fn deserialize_optional_component_transform<'de, D>(
    deserializer: D,
) -> Result<Transform3d, D::Error>
where
    D: Deserializer<'de>,
{
    deserialize_optional(deserializer, Transform3d::parse_3mf)
}

fn deserialize_optional_build_transform<'de, D, T>(deserializer: D) -> Result<T, D::Error>
where
    D: Deserializer<'de>,
    T: BuildTransform,
{
    deserialize_optional(deserializer, T::parse)
}

fn deserialize_optional<'de, D, T>(
    deserializer: D,
    parse: impl FnOnce(&str) -> Result<T, SliceError>,
) -> Result<T, D::Error>
where
    D: Deserializer<'de>,
    T: Default,
{
    let value = String::deserialize(deserializer)?;
    if value.is_empty() {
        Ok(T::default())
    } else {
        parse(&value).map_err(serde::de::Error::custom)
    }
}
