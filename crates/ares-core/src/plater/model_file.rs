//! Add Models (`Plater::add_file` / `Plater::priv::load_files` for named
//! model files): finish a parsed `LoadedModelFile` and append its objects to
//! the open plater at the current plate's empty cell.

use crate::SliceError;
use crate::project::model_file::{LoadedModelFile, ModelFileDecisions};

use super::PlaterSession;

impl PlaterSession {
    /// `Plater::priv::load_files` + `load_model_objects` for one model file
    /// already parsed by `read_model_file`: finish with the window decisions,
    /// append fresh objects, place new instances on the current plate, ground
    /// or auto-drop them and select/register them.
    pub fn add_model_file(
        &mut self,
        loaded: LoadedModelFile,
        decisions: ModelFileDecisions,
        auto_drop: bool,
    ) -> Result<Vec<usize>, SliceError> {
        self.add_geometry_file(loaded, decisions.into(), auto_drop)
    }

    /// Add Models for several files (`Plater::add_file` multi-file path).
    pub fn add_model_files(
        &mut self,
        files: Vec<(LoadedModelFile, ModelFileDecisions)>,
        merge_files: bool,
        auto_drop: bool,
    ) -> Result<Vec<usize>, SliceError> {
        let files = files
            .into_iter()
            .map(|(loaded, decisions)| (loaded, decisions.into()))
            .collect();
        self.add_geometry_files(files, merge_files, auto_drop)
    }
}
