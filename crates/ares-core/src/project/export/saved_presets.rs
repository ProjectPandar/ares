use std::collections::BTreeMap;

use super::{
    MeshResources, SavedPlate, deferred, geometry, invalid, project_settings, write_package,
};
use crate::{
    ConfigOverrides, ConfigSubstitution, LoadSettingsRequest, NativeRefreshPresets,
    PresetCatalogHandle, SliceError, UpwardMachineSource,
    profiles::ProjectPresetRefresh,
    project::{ArchiveLimits, LoadedProfileProject, ProjectArchive},
};

#[path = "saved_presets/orient.rs"]
mod orient;
#[path = "saved_presets/plates.rs"]
mod plates;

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
            (
                refresh_options.0,
                refresh_options.1,
                false,
                (false, false, false, None),
            ),
        )
    }

    /// Apply explicit CLI config overrides after saved preset composition.
    pub fn export_with_refresh_and_overrides(
        self,
        (presets, overrides): (LoadSettingsRequest<'_>, &ConfigOverrides),
        refresh: Option<&NativeRefreshPresets>,
        catalog: Option<&PresetCatalogHandle>,
        (uptodate, skip_modified_gcodes, orient, arrange): (
            bool,
            bool,
            bool,
            (bool, bool, bool, Option<bool>),
        ),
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
            let project = orient::apply(project, orient, arrange)?;
            return export_saved(archive, self.filename, &project);
        }
        if orient {
            return Err(orient::refusal("--orient"));
        }
        if arrange.0 {
            return Err(orient::refusal("--arrange"));
        }
        // The plain branch refuses --orient/--arrange above, so the argv
        // rotation and disabled values reaching the loader are arrange.2
        // and arrange.1; the unsliced tuple carries no y-align argv, so
        // the arrange job default applies (`None`).
        let loaded = geometry::load(self.input, self.filename, arrange.2, arrange.1, None)?;
        let (mut objects, embedded, sharing) = (loaded.objects, loaded.embedded, loaded.sharing);
        // A plain `.3mf` with no embedded record (no settings member and
        // no root metadata) and no preset files completes an empty config
        // from defaults (OrcaSlicer.cpp:4255-4256 after the bbs_3mf.cpp:2042
        // branch is skipped); supplied presets and STL inputs keep the
        // CLI-preset path below.
        let defaults = embedded.is_none()
            && presets.settings.is_empty()
            && presets.filaments.is_empty()
            && self.filename.to_ascii_lowercase().ends_with(".3mf");
        let arranged = defaults
            || embedded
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
                        &mut objects,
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
                            &mut objects,
                        )?
                    }
                    None => project_settings::write(&presets)?,
                }
            }
            None if defaults => project_settings::write_embedded(
                crate::project::raw_settings::ProjectSettingsRaw::default(),
                false,
                overrides,
                &mut objects,
            )?,
            None => project_settings::write(&presets)?,
        };
        // The arranged single instance carries the first allocated label
        // (see the allocation note in `export_saved`); several objects
        // carry one allocated label each, allocated in build order
        // (`source_object`), listed in the arranged order. Plain 3MF
        // inputs carry the loader-simulated labels and sharing keys
        // from `geometry::load`.
        let mesh_sharing = sharing
            .as_ref()
            .and_then(|sharing| MeshResources::for_plain(&objects, &sharing.keys));
        // Plate instances come from the arrange rebuild
        // (`PartPlate.cpp:8374`, `store_to_3mf_structure` at `:8450-8455`);
        // with `--arrange 0` that rebuild never runs and the plate
        // record stays instance-free.
        let saved_plates = if arranged && !arrange.1 {
            vec![SavedPlate::plain(
                objects
                    .iter()
                    .enumerate()
                    .map(|(index, object)| {
                        let identify = sharing.as_ref().map_or_else(
                            || 8 + 4 * object.parts[0].source_object as u32,
                            |sharing| sharing.identifies[index],
                        );
                        (index, 0, identify)
                    })
                    .collect(),
            )]
        } else {
            Vec::new()
        };
        write_package(
            &objects,
            settings,
            None,
            (
                &loaded_metadata,
                saved_plates,
                None,
                (None, None),
                Vec::new(),
                mesh_sharing,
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
    let refuse =
        || deferred("expected at least one saved plate and at least one ordinary part per object");
    if project.plates().is_empty()
        || objects.is_empty()
        || objects
            .iter()
            .any(|object| object.instances().is_empty() || object.volumes().is_empty())
    {
        return Err(refuse());
    }
    let (saved, extras) =
        geometry::from_saved_project_with_extras(archive, project, filename, false, true)?;
    if !extras.auxiliary.is_empty() {
        return Err(deferred("additional saved archive members"));
    }
    project_settings::require_single_nozzle(raw)?;
    let mut raw = raw.clone();
    // `OrcaSlicer.cpp:4226`: the composed config is normalized whole, at
    // zero slice-time filaments, before the full-default completion.
    crate::project::normalize_fdm(&mut raw, 0);
    let settings = project_settings::write_raw(&raw, false)?;
    // Without a loaded ID the writer uses the instance's ObjectBase ID
    // (bbs_3mf.cpp:8596–8601): the allocated label the importer counter
    // assigns in build order (ObjectIdCounter::model_read starts at 4, each
    // object adds 3, Model.hpp:582–588; the first instance allocates 8).
    // Only the first entry per object per plate carries a loaded label
    // upstream (`obj_inst_map.emplace`, bbs_3mf.cpp:5002, applied at
    // :2498; the loader mirrors this), so later instances of one object
    // emit their allocated label here too, not the saved identify ID.
    let saved_plates = plates::saved_plates(project).ok_or_else(refuse)?;
    let plate_maps = plates::plate_maps(project);
    // Regenerated from the loaded entries, as on the scene route
    // (`bbs_3mf.cpp:9079-9126`): pause/template strings come from the
    // composed raw config.
    let custom_gcodes = crate::project::plate_custom_gcodes::save::write(
        project.plates_custom_gcodes(),
        &crate::project::plate_custom_gcodes::save::TickGCodes {
            pause: super::scene::text(&raw, "machine_pause_gcode"),
            template: super::scene::text(&raw, "template_custom_gcode"),
        },
    );
    write_package(
        &saved.objects,
        settings,
        None,
        (
            &project.documents().model_metadata,
            saved_plates,
            extras.previews,
            plate_maps,
            crate::project::layer_height_profiles::stored_members(project.objects())?,
            MeshResources::for_project(project, true),
            None,
            custom_gcodes,
        ),
        None,
    )
}
