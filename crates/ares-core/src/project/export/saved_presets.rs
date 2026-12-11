use std::collections::BTreeMap;

use super::{MeshResources, deferred, geometry, invalid, project_settings, write_package};
use crate::{
    ConfigOverrides, ConfigSubstitution, LoadSettingsRequest, NativeRefreshPresets,
    PresetCatalogHandle, SliceError, UpwardMachineSource,
    profiles::ProjectPresetRefresh,
    project::{ArchiveLimits, LoadedProfileProject, ProjectArchive},
};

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
        let object = geometry::load(self.input, self.filename)?;
        let settings = project_settings::write(&presets)?;
        write_package(
            &[object],
            settings,
            None,
            (
                &BTreeMap::new(),
                Vec::new(),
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

fn export_saved(
    archive: ProjectArchive<'_>,
    filename: &str,
    project: &crate::Project,
) -> Result<Vec<u8>, SliceError> {
    let raw = &project.documents().project_settings_raw;
    project.settings().validate_loaded_config(raw, true)?;
    let objects = project.objects();
    if project.plates().len() != 1
        || objects.is_empty()
        || objects
            .iter()
            .any(|object| object.instances().len() != 1 || object.volumes().is_empty())
    {
        return Err(deferred(
            "expected one saved plate and at least one ordinary part per object",
        ));
    }
    let (saved, extras) =
        geometry::from_saved_project_with_extras(archive, project, filename, false, true)?;
    if !extras.auxiliary.is_empty() {
        return Err(deferred("additional saved archive members"));
    }
    project_settings::require_single_nozzle(raw)?;
    let settings = project_settings::write_raw(raw, false)?;
    // Without a loaded ID the writer uses the instance's ObjectBase ID
    // (bbs_3mf.cpp:8596–8601): the allocated label the importer counter
    // assigns in build order (ObjectIdCounter::model_read starts at 4, each
    // object adds 3, Model.hpp:582–588; the first instance allocates 8).
    // `saved_identify_id` is absent only when the plate metadata carries no
    // non-zero identify ID for the instance; the writer then emits the
    // allocated label, as upstream does with UseLoadedId.
    let saved_instance_ids: Vec<(usize, u32)> = objects
        .iter()
        .enumerate()
        .map(|(index, object)| {
            let instance = &object.instances()[0];
            let id = instance
                .saved_identify_id()
                .filter(|&id| id > 0)
                .unwrap_or_else(|| instance.labeled_id());
            (index, id)
        })
        .collect();
    let plate_maps = plate_maps(project);
    write_package(
        &saved.objects,
        settings,
        None,
        (
            &project.documents().model_metadata,
            saved_instance_ids,
            extras.previews,
            plate_maps,
            crate::project::layer_height_profiles::stored_members(project.objects()),
            MeshResources::for_project(project, true),
            plate_bed_type(project),
        ),
        None,
    )
}

/// The plate's own filament maps as stored (bbs_3mf.cpp:8512-8534): emitted only
/// when the matching plate metadata keys are present.
fn plate_maps(project: &crate::Project) -> (Option<String>, Option<String>) {
    let metadata = &project.documents().model_settings.plates[0].metadata;
    let join = |values: Vec<i32>| {
        values
            .iter()
            .map(i32::to_string)
            .collect::<Vec<_>>()
            .join(" ")
    };
    let maps = metadata
        .iter()
        .rev()
        .find_map(|item| match item.key.as_str() {
            "filament_maps" | "filament_map" => {
                crate::project::plate_config::parse_plate_filament_map(&item.value)
            }
            _ => None,
        });
    let volumes = metadata
        .iter()
        .rev()
        .find_map(|item| match item.key.as_str() {
            "filament_volume_maps" => {
                crate::project::plate_config::parse_plate_volume_map(&item.value)
            }
            _ => None,
        });
    (maps.map(join), volumes.map(join))
}

/// A present plate `bed_type` key is stored as `curr_bed_type` at import
/// (bbs_3mf.cpp:4643-4646, Cool Plate when unparseable) and written back
/// only where that option exists (:8446-8449).
fn plate_bed_type(project: &crate::Project) -> Option<String> {
    let metadata = &project.documents().model_settings.plates.first()?.metadata;
    metadata
        .iter()
        .rev()
        .find_map(|item| match item.key.as_str() {
            "bed_type" => Some(
                crate::project::plate_config::parse_bed_type(&item.value)
                    .unwrap_or(crate::ProjectBedType::CoolPlate)
                    .as_str()
                    .to_owned(),
            ),
            _ => None,
        })
}
