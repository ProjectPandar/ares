use std::collections::BTreeMap;

use super::{SavedPlate, geometry, invalid, project_settings, write_package};

#[path = "saved_presets/saved_export.rs"]
mod saved_export;
use crate::{
    ConfigOverrides, ConfigSubstitution, LoadSettingsRequest, NativeRefreshPresets,
    PresetCatalogHandle, SliceError, UpwardMachineSource,
    profiles::ProjectPresetRefresh,
    project::{ArchiveLimits, LoadedProfileProject, ProjectArchive},
};
use saved_export::export_saved;

/// Unsliced export input, with the first positional 3MF loaded before preset selection.
pub struct CliUnsliced3mf<'a> {
    input: &'a [u8],
    filename: &'a str,
    saved: Option<(ProjectArchive<'a>, Box<LoadedProfileProject>)>,
}

impl<'a> CliUnsliced3mf<'a> {
    pub fn admit(input: &'a [u8], filename: &'a str) -> Result<Self, SliceError> {
        if filename.is_empty() || filename.contains(['/', '\\', '\0']) {
            return Err(invalid(
                "export requires a source filename without a directory",
            ));
        }
        let mut saved = None;
        if filename.to_ascii_lowercase().ends_with(".3mf") {
            let mut archive = ProjectArchive::open(input, ArchiveLimits::PROJECT)?;
            if archive
                .paths()
                .any(|path| path.as_str() == "Metadata/model_settings.config")
            {
                let loaded = LoadedProfileProject::open_for_export(&mut archive)?;
                loaded.validate_post_process()?;
                saved = Some((archive, Box::new(loaded)));
            }
        }
        Ok(Self {
            input,
            filename,
            saved,
        })
    }

    pub fn substitutions(&self) -> &[ConfigSubstitution] {
        self.saved
            .as_ref()
            .map_or(&[], |(_, loaded)| loaded.substitutions())
    }

    pub fn uses_retained_filament_catalog(&self, presets: &LoadSettingsRequest<'_>) -> bool {
        presets.settings.is_empty()
            && presets.filaments.is_empty()
            && self
                .saved
                .as_ref()
                .is_some_and(|(_, loaded)| loaded.is_bbl_family_3mf())
    }

    pub fn upward_source(&self) -> Result<Option<&UpwardMachineSource>, SliceError> {
        match &self.saved {
            Some((_, loaded)) => loaded.upward_source(),
            None => Ok(None),
        }
    }

    pub fn export(self, presets: LoadSettingsRequest<'_>) -> Result<Vec<u8>, SliceError> {
        self.export_with_refresh(presets, None, None, (false, false))
    }

    pub fn export_with_refresh(
        self,
        presets: LoadSettingsRequest<'_>,
        refresh: Option<&NativeRefreshPresets>,
        catalog: Option<&PresetCatalogHandle>,
        refresh_options: (bool, bool),
    ) -> Result<Vec<u8>, SliceError> {
        self.export_with_refresh_and_overrides(
            (presets, &ConfigOverrides::default()),
            refresh,
            catalog,
            refresh_options,
        )
    }

    /// Apply explicit CLI config overrides after saved preset composition.
    pub fn export_with_refresh_and_overrides(
        self,
        (presets, overrides): (LoadSettingsRequest<'_>, &ConfigOverrides),
        refresh: Option<&NativeRefreshPresets>,
        catalog: Option<&PresetCatalogHandle>,
        (uptodate, skip_modified_gcodes): (bool, bool),
    ) -> Result<Vec<u8>, SliceError> {
        let catalog =
            catalog.filter(|_| refresh.is_none() && self.uses_retained_filament_catalog(&presets));
        if let Some((archive, loaded)) = self.saved {
            let retained = refresh.map(|presets| {
                ProjectPresetRefresh::native(presets, skip_modified_gcodes)
                    .with_cli_uptodate(uptodate)
            });
            let project = crate::profiles::project_for_3mf_export(
                (self.input, &presets, overrides),
                loaded,
                retained,
                catalog,
            )?;
            return export_saved(archive, self.filename, &project);
        }
        let (mut object, embedded) = geometry::load(self.input, self.filename)?;
        let arranged = embedded
            .as_ref()
            .is_some_and(|embedded| !embedded.bbl_family);
        let mut loaded_metadata = BTreeMap::new();
        let settings = match embedded {
            Some(embedded) => {
                loaded_metadata = embedded.metadata;
                match embedded.settings {
                    Some(settings) => project_settings::write_embedded(
                        settings,
                        embedded.bbl_family,
                        overrides,
                        &mut object,
                    )?,
                    // No settings member was loaded (bbs_3mf.cpp:2042 branch
                    // skipped): the empty config is completed from defaults
                    // (OrcaSlicer.cpp:4255-4256) unless preset files were
                    // supplied, which keep the CLI-preset path.
                    None if presets.settings.is_empty() && presets.filaments.is_empty() => {
                        project_settings::write_embedded(
                            crate::project::raw_settings::ProjectSettingsRaw::default(),
                            embedded.bbl_family,
                            overrides,
                            &mut object,
                        )?
                    }
                    None => project_settings::write(&presets)?,
                }
            }
            None => project_settings::write(&presets)?,
        };
        // The arranged single instance carries the first allocated label
        // (see the allocation note in `export_saved`).
        let saved_plates = if arranged {
            vec![SavedPlate::plain(vec![(0, 0, 8)])]
        } else {
            Vec::new()
        };
        write_package(
            &[object],
            settings,
            None,
            (
                &loaded_metadata,
                saved_plates,
                None,
                (None, None),
                Vec::new(),
                None,
                None,
            ),
            None,
        )
    }
}
