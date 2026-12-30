//! Window file exports driven from the loaded plater session.

use crate::{SliceError, WindowStlExport, WindowStlTarget};

use super::PlaterSession;

impl PlaterSession {
    /// File > `Export all objects as one STL...` / `... as STLs...`
    /// (`Plater::export_stl` with `selection_only=false`).
    pub fn export_stl_all(
        &self,
        project_filename: &str,
        selection: &[WindowStlTarget],
        multi_stls: bool,
    ) -> Result<WindowStlExport, SliceError> {
        crate::project::export::window_stl::export_all(
            self.project(),
            project_filename,
            selection,
            multi_stls,
        )
    }

    /// Object / multi-selection `Export as one STL...` / `Export as STLs...`
    /// (`Plater::export_stl` with `selection_only=true`).
    pub fn export_stl_selection(
        &self,
        project_filename: &str,
        targets: &[WindowStlTarget],
        multi_stls: bool,
    ) -> Result<WindowStlExport, SliceError> {
        crate::project::export::window_stl::export_selection(
            self.project(),
            project_filename,
            targets,
            multi_stls,
        )
    }
}
