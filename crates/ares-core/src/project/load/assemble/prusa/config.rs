//! `3mf.cpp:2017–2120`: Prusa triangle ranges and scoped model metadata.

use serde::Deserialize;

#[derive(Deserialize)]
pub(super) struct PrusaConfig {
    #[serde(rename = "object", default)]
    pub objects: Vec<PrusaObject>,
}

#[derive(Deserialize)]
pub(super) struct PrusaObject {
    #[serde(rename = "@id")]
    pub id: u32,
    #[serde(rename = "metadata", default)]
    pub metadata: Vec<PrusaMetadata>,
    #[serde(rename = "volume", default)]
    pub volumes: Vec<PrusaVolume>,
}

#[derive(Deserialize)]
pub(super) struct PrusaVolume {
    #[serde(rename = "@firstid")]
    pub first: usize,
    #[serde(rename = "@lastid")]
    pub last: usize,
    #[serde(rename = "metadata", default)]
    pub metadata: Vec<PrusaMetadata>,
}

#[derive(Deserialize)]
pub(super) struct PrusaMetadata {
    #[serde(rename = "@type")]
    scope: String,
    #[serde(rename = "@key")]
    key: String,
    #[serde(rename = "@value")]
    value: String,
}

pub(super) fn value<'a>(metadata: &'a [PrusaMetadata], scope: &str, key: &str) -> Option<&'a str> {
    metadata
        .iter()
        .rev()
        .find(|entry| entry.scope == scope && entry.key == key)
        .map(|entry| entry.value.as_str())
}
