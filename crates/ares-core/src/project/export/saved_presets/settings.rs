use std::collections::BTreeMap;

use super::{geometry, project_settings};
use crate::{ConfigOverrides, LoadSettingsRequest, SliceError};

pub(super) fn resolve_plain_settings(
    embedded: Option<geometry::load::PlainEmbedded>,
    defaults: bool,
    (presets, overrides): (&LoadSettingsRequest<'_>, &ConfigOverrides),
    (loaded_filament_count, uptodate): (usize, bool),
) -> Result<(Vec<u8>, BTreeMap<String, String>), SliceError> {
    let Some(embedded) = embedded else {
        let settings = if defaults {
            project_settings::write_embedded(
                crate::project::raw_settings::ProjectSettingsRaw::default(),
                false,
                overrides,
                0,
                uptodate,
            )?
        } else {
            project_settings::write(presets)?
        };
        return Ok((settings, BTreeMap::new()));
    };
    let settings = match embedded.settings {
        Some(settings) => project_settings::write_embedded(
            settings,
            embedded.bbl_family,
            overrides,
            loaded_filament_count,
            uptodate,
        )?,
        // No settings member was loaded (bbs_3mf.cpp:2042 branch skipped):
        // the empty config is completed from defaults (OrcaSlicer.cpp:4255-4256)
        // unless preset files were supplied, which keep the CLI-preset path.
        None if presets.settings.is_empty() && presets.filaments.is_empty() => {
            project_settings::write_embedded(
                crate::project::raw_settings::ProjectSettingsRaw::default(),
                embedded.bbl_family,
                overrides,
                0,
                uptodate,
            )?
        }
        None => project_settings::write(presets)?,
    };
    Ok((settings, embedded.metadata))
}
