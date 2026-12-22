use serde::{Deserialize, Deserializer};

use crate::SliceError;

use super::transform::Transform3d;
use build_transform::BuildTransform;

pub(crate) const MATERIAL_NAMESPACE: &str =
    "http://schemas.microsoft.com/3dmanufacturing/material/2015/02";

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
            match (&object.mesh, &object.components) {
                (Some(mesh), None) => mesh.validate(self.unit.millimeter_factor())?,
                (None, Some(_)) => {}
                _ => {
                    return Err(SliceError::InvalidInput(format!(
                        "project object {} must contain exactly one mesh or components element",
                        object.id
                    )));
                }
            }
        }
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq)]
#[serde(rename_all = "lowercase")]
pub(crate) enum ModelUnit {
    Micron,
    #[default]
    Millimeter,
    Centimeter,
    Inch,
    Foot,
    Meter,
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

#[derive(Debug, Deserialize, PartialEq)]
pub(crate) struct ModelMetadata {
    #[serde(rename = "@name", default)]
    pub name: String,
    #[serde(rename = "$text", default)]
    pub value: String,
}

#[derive(Debug, Deserialize, PartialEq)]
pub(crate) struct Resources {
    #[serde(rename = "colorgroup", default)]
    pub color_groups: Vec<MaterialColorGroup>,
    #[serde(rename = "object", default)]
    pub objects: Vec<ModelObject>,
}

#[derive(Debug, Deserialize, PartialEq)]
pub(crate) struct MaterialColorGroup {
    #[serde(rename = "@id", default)]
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
    #[serde(rename = "@id", default)]
    pub id: u32,
    #[serde(rename = "@name", default)]
    pub name: String,
    #[serde(rename = "@pid", default, deserialize_with = "deserialize_pid")]
    pub pid: i32,
    #[serde(rename = "@type", default)]
    pub object_type: ModelObjectType,
    pub mesh: Option<Mesh>,
    pub components: Option<Components>,
}

#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq)]
#[serde(rename_all = "lowercase")]
pub(crate) enum ModelObjectType {
    #[default]
    #[serde(alias = "")]
    Model,
    Other,
}

#[derive(Debug, Deserialize, PartialEq)]
pub(crate) struct Mesh {
    pub vertices: Vertices,
    pub triangles: Triangles,
}

impl Mesh {
    fn validate(&self, millimeter_factor: f32) -> Result<(), SliceError> {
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
        let vertex_count = self.vertices.vertices.len();
        if self.triangles.triangles.iter().any(|triangle| {
            [triangle.v1, triangle.v2, triangle.v3]
                .into_iter()
                .any(|index| usize::try_from(index).map_or(true, |index| index >= vertex_count))
        }) {
            return Err(SliceError::InvalidInput(
                "project mesh triangle references a missing vertex".to_owned(),
            ));
        }
        Ok(())
    }
}

#[derive(Debug, Deserialize, PartialEq)]
pub(crate) struct Vertices {
    #[serde(rename = "vertex", default)]
    pub vertices: Vec<Vertex>,
}

// bbs_3mf.cpp:3772-3782 / :5485-5495: missing x/y/z read as zero (bbs_get_attribute_value_float).
#[derive(Debug, Deserialize, PartialEq)]
pub(crate) struct Vertex {
    #[serde(rename = "@x", default)]
    pub x: f32,
    #[serde(rename = "@y", default)]
    pub y: f32,
    #[serde(rename = "@z", default)]
    pub z: f32,
}

#[derive(Debug, Deserialize, PartialEq)]
pub(crate) struct Triangles {
    #[serde(rename = "triangle", default)]
    pub triangles: Vec<Triangle>,
}

// bbs_3mf.cpp:508-514 / :3813-3819 / :5526-5532: absent triangle indices read as zero.
#[derive(Debug, Deserialize, PartialEq)]
pub(crate) struct Triangle {
    #[serde(rename = "@v1", default)]
    pub v1: u32,
    #[serde(rename = "@v2", default)]
    pub v2: u32,
    #[serde(rename = "@v3", default)]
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
    #[serde(rename = "@objectid")]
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

#[derive(Debug, Deserialize, PartialEq)]
#[serde(bound(deserialize = "T: BuildTransform"))]
pub(crate) struct BuildItem<T> {
    #[serde(rename = "@xml:path", default)]
    pub path: Option<String>,
    #[serde(rename = "@objectid")]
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
        deserialize_with = "deserialize_binary_bool"
    )]
    pub printable: bool,
    #[serde(
        rename = "@auto_drop",
        default = "default_true",
        deserialize_with = "deserialize_binary_bool"
    )]
    pub auto_drop: bool,
}

fn default_true() -> bool {
    true
}

fn deserialize_pid<'de, D>(deserializer: D) -> Result<i32, D::Error>
where
    D: Deserializer<'de>,
{
    let value = String::deserialize(deserializer)?;
    let unsigned = value
        .strip_prefix('+')
        .or_else(|| value.strip_prefix('-'))
        .unwrap_or(&value);
    let digit_count = unsigned
        .as_bytes()
        .iter()
        .take_while(|byte| byte.is_ascii_digit())
        .count();
    let sign_len = value.len() - unsigned.len();
    Ok(value[..sign_len + digit_count].parse().unwrap_or(0))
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

fn deserialize_binary_bool<'de, D>(deserializer: D) -> Result<bool, D::Error>
where
    D: Deserializer<'de>,
{
    let value = String::deserialize(deserializer)?;
    let value = value.trim_ascii_start().as_bytes();
    let digits = value
        .strip_prefix(b"+")
        .or_else(|| value.strip_prefix(b"-"))
        .unwrap_or(value);
    Ok(digits
        .iter()
        .take_while(|digit| digit.is_ascii_digit())
        .any(|digit| *digit != b'0'))
}
