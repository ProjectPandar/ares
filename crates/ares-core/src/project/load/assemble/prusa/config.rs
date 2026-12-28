//! `3mf.cpp:396–415,2017–2120,2233–2270`: Prusa triangle ranges and scoped model metadata.

use crate::project::{PreciseSeamType, ProjectVolumeType};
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

/// `Format/3mf.cpp:396-415`: `type_from_string`.
fn volume_type_from_string(value: &str) -> (ProjectVolumeType, Option<PreciseSeamType>) {
    match value {
        "1" | "ParameterModifier" => (ProjectVolumeType::ParameterModifier, None),
        "ModelPart" => (ProjectVolumeType::ModelPart, None),
        "NegativeVolume" => (ProjectVolumeType::NegativeVolume, None),
        "SupportEnforcer" => (ProjectVolumeType::SupportEnforcer, None),
        "SupportBlocker" => (ProjectVolumeType::SupportBlocker, None),
        other => match PreciseSeamType::from_wire(other) {
            Some(seam) => (ProjectVolumeType::ParameterModifier, Some(seam)),
            None => (ProjectVolumeType::ModelPart, None),
        },
    }
}

/// `Format/3mf.cpp:2233-2270`: ordered `modifier`, `volume_type`, and deferred `precise_seam_type`.
pub(super) fn resolve_volume_type(
    metadata: &[PrusaMetadata],
) -> (ProjectVolumeType, Option<PreciseSeamType>) {
    let mut volume_type = ProjectVolumeType::ModelPart;
    let mut precise_seam = None;
    let mut seam_candidate = None;
    for entry in metadata.iter().filter(|entry| entry.scope == "volume") {
        match entry.key.as_str() {
            "modifier" if entry.value == "1" => {
                volume_type = ProjectVolumeType::ParameterModifier;
                precise_seam = None;
            }
            "volume_type" => (volume_type, precise_seam) = volume_type_from_string(&entry.value),
            "precise_seam_type" => seam_candidate = Some(entry.value.as_str()),
            _ => {}
        }
    }
    if volume_type == ProjectVolumeType::ParameterModifier
        && precise_seam.is_none()
        && let Some(seam) = seam_candidate.and_then(PreciseSeamType::from_wire)
    {
        precise_seam = Some(seam);
    }
    (volume_type, precise_seam)
}
