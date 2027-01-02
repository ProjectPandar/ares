//! `Model::read_from_archive` and `Plater::load_files` archive import boundary.

mod strategy;
mod version;

use super::model_xml::ModelMetadata;
use crate::{ProfileSliceRequest, Project, ProjectPresetWarning, SliceError};
use std::collections::BTreeMap;
pub use strategy::LoadStrategy;
use version::Version;

#[derive(Clone, Copy, Debug, Eq, PartialEq, serde::Serialize)]
pub enum ThreeMfOrigin {
    #[serde(rename = "From_Orca")]
    Orca,
    #[serde(rename = "From_BBS")]
    Bambu,
    #[serde(rename = "From_Prusa")]
    Prusa,
    #[serde(rename = "From_Other")]
    Other,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ThreeMfImportDecision {
    Project,
    Geometry,
}

#[derive(Debug, serde::Serialize)]
pub struct ThreeMfImportInfo {
    pub origin: ThreeMfOrigin,
    pub file_version: String,
    pub config_loaded: BTreeMap<String, String>,
    pub strategy_mask: u32,
    pub deferred_strategy_mask: u32,
    pub effective_strategy: ThreeMfImportDecision,
    pub message: Option<&'static str>,
    pub preset_warning: Option<ProjectPresetWarning>,
    pub config_substitutions: Vec<crate::ConfigSubstitution>,
}

#[derive(Debug)]
pub struct ThreeMfImport {
    pub model: Project,
    pub info: ThreeMfImportInfo,
    pub(crate) auxiliary: Vec<(String, Vec<u8>)>,
    pub published: Option<crate::project::load::PublishedConfig>,
}

/// Import a 3MF archive using Native request bits and project or current presets.
pub async fn import_three_mf(
    input: impl AsRef<[u8]>,
    strategy: LoadStrategy,
    request: ProfileSliceRequest<'_>,
) -> Result<ThreeMfImport, SliceError> {
    if request.filename.is_empty() {
        return Err(SliceError::InvalidInput(
            "model filename is required".to_owned(),
        ));
    }
    let mut imported = super::load::import_archive(input.as_ref(), strategy, request)?;
    if strategy.contains(LoadStrategy::LOAD_AUXILIARY) {
        imported.auxiliary = super::export::archive_auxiliaries(input.as_ref())?;
    }
    if request.placement == crate::Placement::Center {
        crate::project_slice::center_profile_project(&mut imported.model);
    }
    Ok(imported)
}

pub(super) struct ArchiveIdentity {
    pub origin: ThreeMfOrigin,
    version: Version,
    pub format_version: u32,
}

impl ArchiveIdentity {
    // PrusaFileParser's Application match is sticky; Bambu's metadata keys are literal.
    pub fn from_metadata(metadata: &[ModelMetadata], prusa_detector_enabled: bool) -> Self {
        let mut application_seen = false;
        let prusa = prusa_detector_enabled
            && metadata.iter().any(|entry| {
                application_seen |= entry.name.contains("Application");
                application_seen && entry.value.contains("PrusaSlicer")
            });
        let mut result = Self {
            origin: if prusa {
                ThreeMfOrigin::Prusa
            } else {
                ThreeMfOrigin::Other
            },
            version: Version::default(),
            format_version: 0,
        };
        let mut tagged = None;
        for entry in metadata {
            match entry.name.as_str() {
                "slic3rpe:Version3mf" if prusa => result.format_version = native_uint(&entry.value),
                "BambuStudio:3mfVersion" | "slic3rpe:Version3mf" if !prusa => {
                    result.format_version = native_uint(&entry.value)
                }
                "Application" if !prusa => result.read_application(&entry.value),
                "OrcaSlicer" if !prusa => tagged = Version::parse(&entry.value),
                _ => {}
            }
        }
        if let Some(version) = tagged {
            result.origin = ThreeMfOrigin::Orca;
            result.version = version;
        }
        result
    }

    fn read_application(&mut self, value: &str) {
        if let Some(version) = value
            .strip_prefix("BambuStudio-")
            .or_else(|| value.strip_prefix("OrcaSlicer-"))
        {
            self.origin = ThreeMfOrigin::Bambu;
            self.version = Version::parse(version).unwrap_or_default();
        }
    }

    pub fn info(
        &self,
        strategy: LoadStrategy,
        config_loaded: BTreeMap<String, String>,
    ) -> ThreeMfImportInfo {
        let wants_config = strategy.contains(LoadStrategy::LOAD_CONFIG);
        let empty = config_loaded.is_empty();
        let (project, message) = match self.origin {
            ThreeMfOrigin::Prusa => (false, wants_config.then_some("unsupported_geometry")),
            ThreeMfOrigin::Orca
                if wants_config
                    && (self
                        .version
                        .compare(&Version::parse("2.5.0-beta").unwrap())
                        .is_gt()
                        || self
                            .version
                            .compare(&Version::parse("2.3.1-alpha").unwrap())
                            .is_eq()) =>
            {
                (true, None)
            }
            ThreeMfOrigin::Orca => (
                wants_config && !empty,
                (wants_config && empty).then_some("old_orca_geometry"),
            ),
            ThreeMfOrigin::Bambu
                if self
                    .version
                    .compare(&Version::parse("2.3.1-alpha").unwrap())
                    .is_eq() =>
            {
                (wants_config, None)
            }
            ThreeMfOrigin::Bambu => (
                wants_config && !empty,
                (wants_config && empty).then_some(
                    if self
                        .version
                        .compare(&Version::parse("2.3.2").unwrap())
                        .is_gt()
                    {
                        "bambu_geometry"
                    } else {
                        "older_geometry"
                    },
                ),
            ),
            ThreeMfOrigin::Other => (wants_config && !empty, None),
        };
        ThreeMfImportInfo {
            origin: self.origin,
            file_version: self.version.native_text(),
            config_loaded,
            strategy_mask: strategy.bits(),
            deferred_strategy_mask: strategy.bits() & !0x0f,
            effective_strategy: if project {
                ThreeMfImportDecision::Project
            } else {
                ThreeMfImportDecision::Geometry
            },
            message,
            preset_warning: None,
            config_substitutions: Vec::new(),
        }
    }
}

fn native_uint(text: &str) -> u32 {
    text.trim_ascii_start()
        .split(|c: char| !c.is_ascii_digit())
        .next()
        .unwrap_or("")
        .parse()
        .unwrap_or(0)
}
