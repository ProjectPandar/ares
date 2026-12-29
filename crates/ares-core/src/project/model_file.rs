//! Open-model-file loading boundary (`Model::read_from_file` + Plater load
//! order, TODO 625 slice A).

use serde::Serialize;

use crate::{Project, SliceError};

pub(crate) use super::domain::model_file::{
    center_raw_volumes, measure_too_large, merge_multipart, prepare_raw, scale_object_mesh,
};

/// File formats handled by the named model boundary.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum ModelFileFormat {
    Stl,
    Oltp,
    Obj,
    Amf,
    Drc,
    ThreeMf,
    Step,
}

impl ModelFileFormat {
    /// `Model::read_from_file` (`Model.cpp:353-466`): suffix dispatch, case-insensitive.
    pub fn from_filename(filename: &str) -> Option<Self> {
        let lower = filename.to_ascii_lowercase();
        if lower.ends_with(".stl") {
            Some(Self::Stl)
        } else if lower.ends_with(".oltp") {
            Some(Self::Oltp)
        } else if lower.ends_with(".obj") {
            Some(Self::Obj)
        } else if lower.ends_with(".amf") {
            Some(Self::Amf)
        } else if lower.ends_with(".drc") {
            Some(Self::Drc)
        } else {
            None
        }
    }

    /// The format word the scene data reports (`stl` covers OLTP).
    pub fn word(self) -> &'static str {
        match self {
            Self::Stl | Self::Oltp => "stl",
            Self::Obj => "obj",
            Self::Amf => "amf",
            Self::Drc => "drc",
            Self::ThreeMf => "3mf",
            Self::Step => "step",
        }
    }
}

/// The file's leaf name, as the original names objects from the path.
pub fn leaf_name(filename: &str) -> &str {
    filename
        .rsplit(['/', '\\'])
        .next()
        .filter(|name| !name.is_empty())
        .unwrap_or(filename)
}

/// Unit hint detected from the object volumes (`Model.cpp:978-1028`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum ModelUnitHint {
    Meters,
    Inches,
}

/// User answer to the unit hint prompt.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum ModelUnitScale {
    Meters,
    Inches,
}

/// Scripted answers applied by [`finish_model_file`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ModelFileDecisions {
    pub unit_scale: Option<ModelUnitScale>,
    pub merge_multipart: bool,
}

/// One `Object too large` answer: the instance's XY size against the current
/// build volume minus 2 mm (`Plater.cpp:10341,10377-10403`). `scale_mesh` is
/// the `max_ratio > 10000` one-button branch, which always scales the mesh;
/// otherwise the caller's yes/no answer scales the instance.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ModelTooLarge {
    pub object: usize,
    pub instance: usize,
    pub ratio: f64,
    pub scale_mesh: bool,
}

/// Typed facts reported by [`read_model_file`]; no window text lives in core.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ModelFileInfo {
    pub format: ModelFileFormat,
    pub object_names: Vec<String>,
    pub use_inches: bool,
    pub zero_volume_removed: usize,
    pub unit_hint: Option<ModelUnitHint>,
    pub multipart: bool,
    pub colors_dropped: bool,
    pub must_not_center: bool,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub too_large: Vec<ModelTooLarge>,
}

/// Answers to the geometry-add questions: the named model decisions plus the
/// `Object too large` yes/no answers in `ModelFileInfo::too_large` order.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct GeometryDecisions {
    pub model: ModelFileDecisions,
    pub scale_too_large: Vec<bool>,
}

impl From<ModelFileDecisions> for GeometryDecisions {
    fn from(model: ModelFileDecisions) -> Self {
        Self {
            model,
            scale_too_large: Vec::new(),
        }
    }
}

/// Parsed model held between the read and finish calls.
#[derive(Clone, Debug)]
pub struct LoadedModelFile {
    pub(crate) project: Project,
    pub(crate) info: ModelFileInfo,
}

impl LoadedModelFile {
    pub fn info(&self) -> &ModelFileInfo {
        &self.info
    }
}

/// Read `bytes` once according to the file suffix. Empty names become the
/// file name; zero-volume objects are removed; AMF config metadata is dropped.
pub fn read_model_file(filename: &str, bytes: &[u8]) -> Result<LoadedModelFile, SliceError> {
    super::domain::model_file::read(filename, bytes)
}

/// Orient, convert, optionally merge and place the already parsed model.
pub fn finish_model_file(
    loaded: LoadedModelFile,
    decisions: ModelFileDecisions,
    preferred_orientation_deg: f64,
    bed_center: [f64; 2],
) -> Result<Project, SliceError> {
    super::domain::model_file::finish(
        loaded.project,
        &loaded.info,
        decisions,
        preferred_orientation_deg,
        bed_center,
    )
}

/// Whether the filename selects the named model boundary (not 3MF/STEP;
/// STL keeps its existing byte route in the browser profile path).
pub fn uses_model_file(filename: &str) -> bool {
    ModelFileFormat::from_filename(filename).is_some_and(|format| format != ModelFileFormat::Stl)
}
