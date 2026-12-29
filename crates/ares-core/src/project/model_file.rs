//! Open-model-file loading boundary (`Model::read_from_file` + Plater load
//! order, TODO 625 slice A).

use serde::Serialize;

use crate::{Project, SliceError};

/// File formats handled by the named model boundary.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum ModelFileFormat {
    Stl,
    Oltp,
    Obj,
    Amf,
    Drc,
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

/// Finishes several already-read model files together (`Plater::add_file`
/// multi-file path): each file keeps its own unit/multipart decisions, then
/// the combined model is optionally merged to one multipart object and
/// centered/grounded/instanced like one file.
pub(crate) fn finish_model_files(
    files: Vec<(LoadedModelFile, ModelFileDecisions)>,
    merge_files: bool,
    preferred_orientation_deg: f64,
) -> Result<Project, SliceError> {
    let mut objects = Vec::new();
    for (loaded, decisions) in files {
        let info = loaded.info.clone();
        let project = super::domain::model_file::prepare_raw(
            loaded.project,
            &info,
            decisions,
            preferred_orientation_deg,
        );
        objects.extend(project.into_objects());
    }
    let mut project = Project::from_stl_objects("combined", objects);
    if merge_files {
        super::domain::model_file::merge_multipart(&mut project);
    }
    let info = ModelFileInfo {
        format: ModelFileFormat::Stl,
        object_names: Vec::new(),
        use_inches: false,
        zero_volume_removed: 0,
        unit_hint: None,
        multipart: false,
        colors_dropped: false,
        must_not_center: false,
    };
    finish_model_file(
        LoadedModelFile { project, info },
        ModelFileDecisions::default(),
        0.0,
        [0.0, 0.0],
    )
}
