//! Project-embedded presets (`PresetBundle::get_current_project_embedded_presets`,
//! `bbs_3mf.cpp:2060-2082,2824-2918,8208-8245`): catalog presets whose
//! `from` is `project` are written into the saved 3MF.

use super::loaded::loaded_catalog;
use crate::{SliceError, project::ProjectPreset};

pub(crate) fn project_embedded_presets(
    catalog_json: &str,
) -> Result<Vec<ProjectPreset>, SliceError> {
    loaded_catalog(catalog_json)?
        .catalog
        .project_embedded_presets()
}
