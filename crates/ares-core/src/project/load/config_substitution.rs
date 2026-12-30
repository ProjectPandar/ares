use std::collections::BTreeSet;

use crate::SliceError;
use crate::project::{ArchiveLimits, ProjectArchive};

use super::{model_settings, settings, volume_metadata};

/// One value the 3MF load replaced (`ConfigSubstitution`, `Config.hpp:263-267`): the option key,
/// the wire text it carried and the value it now holds, serialized.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize)]
pub struct ConfigSubstitution {
    pub key: String,
    pub old_value: String,
    pub new_value: String,
}

impl ConfigSubstitution {
    pub(crate) fn new(key: &str, old_value: &str, new_value: &str) -> Self {
        Self {
            key: key.to_owned(),
            old_value: old_value.to_owned(),
            new_value: new_value.to_owned(),
        }
    }

    /// `Model.cpp:515` + `Config.hpp:2639-2645`: sort and deduplicate load
    /// substitutions across all 3MF config members by `(opt_key, old_value)`.
    pub(crate) fn sort_remove_duplicates(substitutions: &mut Vec<Self>) {
        substitutions.sort_by(|lhs, rhs| {
            lhs.key
                .cmp(&rhs.key)
                .then_with(|| lhs.old_value.cmp(&rhs.old_value))
        });
        substitutions.dedup_by(|lhs, rhs| lhs.key == rhs.key && lhs.old_value == rhs.old_value);
    }
}

/// The substitutions the 3MF load makes across `project_settings.config`,
/// `Metadata/model_settings.config`, and `Metadata/layer_config_ranges.xml`
/// (`config_substitutions` of `Model::read_from_file`, `OrcaSlicer.cpp:1737-1758`,
/// `Model.cpp:515`), which the CLI reports after the load
/// (`cli_report_config_substitutions`, `:1992`).
pub fn project_config_substitutions(
    input: impl AsRef<[u8]>,
) -> Result<Vec<ConfigSubstitution>, SliceError> {
    let mut archive = ProjectArchive::open(input.as_ref(), ArchiveLimits::PROJECT)?;
    let archive_paths = archive.paths().cloned().collect::<BTreeSet<_>>();
    let (mut raw, mut substitutions) =
        settings::read_project_settings(&mut archive)?.unwrap_or_default();
    settings::normalize_embedded(&mut raw, &mut substitutions);
    if let Some(model_settings) = model_settings::load(&mut archive)? {
        for object in &model_settings.objects {
            substitutions.extend(object.substitutions.iter().cloned());
            for part in &object.parts {
                volume_metadata::collect_substitutions(part, &mut substitutions)?;
            }
        }
    }
    super::super::layer_config_ranges::read_substitutions(
        &mut archive,
        &archive_paths,
        &mut substitutions,
    )?;
    ConfigSubstitution::sort_remove_duplicates(&mut substitutions);
    Ok(substitutions)
}
