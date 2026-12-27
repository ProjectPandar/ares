//! bbs_3mf.cpp:3582-3593,4142-4160: metadata may surround structural children.

use serde::{Deserialize, Deserializer, de::IgnoredAny};

use super::{Build, BuildTransform, ModelDocument, ModelMetadata, ModelUnit, Resources};

#[derive(Deserialize)]
#[serde(bound(deserialize = "B: Deserialize<'de>"))]
struct DocumentWire<B> {
    #[serde(rename = "@unit", default)]
    unit: ModelUnit,
    #[serde(rename = "@requiredextensions", default)]
    required_extensions: String,
    #[serde(rename = "$value", default)]
    children: Vec<DocumentChild<B>>,
}

#[derive(Deserialize)]
#[serde(bound(deserialize = "B: Deserialize<'de>"))]
enum DocumentChild<B> {
    #[serde(rename = "metadata")]
    Metadata(ModelMetadata),
    #[serde(rename = "resources")]
    Resources(Resources),
    #[serde(rename = "build")]
    Build(B),
    #[serde(other)]
    Other,
}

trait MergeBuild {
    fn merge(&mut self, other: Self);

    fn collect_metadata(&self, _metadata: &mut Vec<ModelMetadata>) {}
}

fn collect_groups<'a>(
    groups: impl IntoIterator<Item = &'a super::MetadataGroup>,
    metadata: &mut Vec<ModelMetadata>,
) {
    for group in groups {
        metadata.extend(group.metadata.iter().cloned());
    }
}

impl<T: BuildTransform> MergeBuild for Build<T> {
    fn merge(&mut self, other: Self) {
        self.items.extend(other.items);
    }

    fn collect_metadata(&self, metadata: &mut Vec<ModelMetadata>) {
        collect_groups(
            self.items.iter().flat_map(|item| &item.metadata_groups),
            metadata,
        );
    }
}

impl MergeBuild for Option<IgnoredAny> {
    fn merge(&mut self, other: Self) {
        if self.is_none() {
            *self = other;
        }
    }
}

fn read_document<'de, D, B>(deserializer: D) -> Result<ModelDocument<B>, D::Error>
where
    D: Deserializer<'de>,
    B: Deserialize<'de> + Default + MergeBuild,
{
    let wire = DocumentWire::<B>::deserialize(deserializer)?;
    let mut metadata = Vec::new();
    let mut resources = Resources::default();
    let mut build = B::default();
    for child in wire.children {
        match child {
            DocumentChild::Metadata(entry) => metadata.push(entry),
            DocumentChild::Resources(value) => {
                collect_groups(
                    value
                        .objects
                        .iter()
                        .flat_map(|object| &object.metadata_groups),
                    &mut metadata,
                );
                resources.merge(value);
            }
            DocumentChild::Build(value) => {
                value.collect_metadata(&mut metadata);
                build.merge(value);
            }
            DocumentChild::Other => {}
        }
    }
    Ok(ModelDocument {
        unit: wire.unit,
        required_extensions: wire.required_extensions,
        metadata,
        resources,
        build,
    })
}

impl<'de, T: BuildTransform> Deserialize<'de> for ModelDocument<Build<T>> {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        read_document::<D, Build<T>>(deserializer)
    }
}

impl<'de> Deserialize<'de> for ModelDocument<Option<IgnoredAny>> {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        // ObjectImporter ignores resource-document build/item payloads.
        read_document::<D, Option<IgnoredAny>>(deserializer)
    }
}
