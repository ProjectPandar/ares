//! Add Models (`Plater::add_file` / `Plater::priv::load_files` for named
//! model files): prepare and append objects to the open plater.

use crate::SliceError;
use crate::project::model_file::{LoadedModelFile, ModelFileDecisions};

use super::PlaterSession;

impl PlaterSession {
    /// Convenience for callers whose files raise no `Object too large` question:
    /// prepare, refuse missing answers, then add.
    pub fn add_model_file(
        &mut self,
        loaded: LoadedModelFile,
        decisions: ModelFileDecisions,
        auto_drop: bool,
    ) -> Result<Vec<usize>, SliceError> {
        let prepared = self.prepare_geometry_file(loaded, decisions, auto_drop)?;
        self.add_geometry_without_questions(prepared)
    }

    /// Add Models for several files (`Plater::add_file` multi-file path).
    pub fn add_model_files(
        &mut self,
        files: Vec<(LoadedModelFile, ModelFileDecisions)>,
        merge_files: bool,
        auto_drop: bool,
    ) -> Result<Vec<usize>, SliceError> {
        let prepared = self.prepare_geometry_files(files, merge_files, auto_drop)?;
        self.add_geometry_without_questions(prepared)
    }
}
