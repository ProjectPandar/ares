use std::collections::BTreeMap;

use super::saved_assets::{ImageChanges, PlateImages};
use super::{
    MeshResources, SavedPlate, deferred, geometry, invalid, project_settings, write_package,
};
use crate::{
    CliSavedProjectTransform, ConfigOverrides, ConfigSubstitution, LoadSettingsRequest,
    NativeRefreshPresets, PresetCatalogHandle, SliceError, UpwardMachineSource,
    options::flush_matrix::{self, PreparationContext},
    profiles::ProjectPresetRefresh,
    project::{ArchiveLimits, LoadedProfileProject, ProjectArchive},
};

#[path = "saved_presets/options.rs"]
mod options;
#[path = "saved_presets/orient.rs"]
mod orient;
#[path = "saved_presets/plates.rs"]
mod plates;
pub(crate) use plates::sliced_plate_instances;
pub(super) use plates::{assign_geometric, plate_maps};

/// Unsliced export input, with the first positional 3MF loaded before preset selection.
pub struct CliUnsliced3mf<'a> {
    input: &'a [u8],
    filename: &'a str,
    saved: Option<(ProjectArchive<'a>, Box<LoadedProfileProject>)>,
    many: Option<Vec<(&'a [u8], &'a str)>>,
    repair: bool,
    min_save: bool,
    transforms: Vec<CliSavedProjectTransform>,
    ensure_on_bed: bool,
    model_metadata: Vec<(String, String)>,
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
            let mut archive = ProjectArchive::open(input, ArchiveLimits::PROJECT)
                .map_err(SliceError::model_read)?;
            if archive
                .paths()
                .any(|path| path.as_str() == "Metadata/model_settings.config")
            {
                let loaded = LoadedProfileProject::open_for_export(&mut archive, filename)?;
                saved = Some((archive, Box::new(loaded)));
            }
        }
        Ok(Self {
            input,
            filename,
            saved,
            many: None,
            repair: false,
            min_save: false,
            transforms: Vec::new(),
            ensure_on_bed: false,
            model_metadata: Vec::new(),
        })
    }

    /// Merge several plain CLI inputs into one unsliced project.
    pub fn admit_many(inputs: &[(&'a [u8], &'a str)]) -> Result<Self, SliceError> {
        if inputs.is_empty() {
            return Err(deferred("expected at least one input model"));
        }
        for (_, filename) in inputs {
            if filename.is_empty() || filename.contains(['/', '\\', '\0']) {
                return Err(invalid(
                    "export requires a source filename without a directory",
                ));
            }
            if !filename.to_ascii_lowercase().ends_with(".3mf") {
                return Err(deferred("expected an STL or a plain 3MF"));
            }
        }
        Ok(Self {
            input: &[],
            filename: "",
            saved: None,
            many: Some(inputs.to_vec()),
            repair: false,
            min_save: false,
            transforms: Vec::new(),
            ensure_on_bed: false,
            model_metadata: Vec::new(),
        })
    }

    pub fn substitutions(&self) -> &[ConfigSubstitution] {
        self.saved
            .as_ref()
            .map_or(&[], |(_, loaded)| loaded.substitutions())
    }

    pub fn upward_source(&self) -> Result<Option<&UpwardMachineSource>, SliceError> {
        match &self.saved {
            Some((_, loaded)) => loaded.upward_source(),
            None => Ok(None),
        }
    }

    pub fn is_bbl_family_3mf(&self) -> bool {
        self.saved
            .as_ref()
            .is_some_and(|(_, loaded)| loaded.is_bbl_family_3mf())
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
                None,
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
            Option<crate::OrientationDiagnostic<'_>>,
            orient::ArrangeFlags,
        ),
    ) -> Result<Vec<u8>, SliceError> {
        let catalog = catalog.filter(|_| {
            refresh.is_none() && presets.settings.is_empty() && presets.filaments.is_empty()
        });
        if let Some((archive, mut loaded)) = self.saved {
            let loaded_filament_count = presets
                .filaments
                .iter()
                .filter(|file| !file.json.is_empty())
                .count();
            if uptodate && !loaded.is_bbl_family_3mf() {
                loaded.apply_unmarked_uptodate_fields(
                    presets.settings.is_empty(),
                    presets.filaments.is_empty(),
                )?;
            }
            let recoloured = flush_matrix::recoloured(loaded.project(), overrides)?;
            let regenerate_thumbnails = loaded.project().is_pre_1_5_9_project();
            let retained = refresh.map(|presets| {
                ProjectPresetRefresh::native(presets, skip_modified_gcodes)
                    .with_cli_uptodate(uptodate)
            });
            let bbl_family = loaded.is_bbl_family_3mf();
            let (mut project, preparation) = crate::profiles::project_for_3mf_export(
                (self.input, &presets, overrides),
                loaded,
                retained,
                (catalog, uptodate),
            )?;
            if !bbl_family {
                // OrcaSlicer.cpp:1967-1979 drops the objects of other files.
                project.ensure_import_objects_on_bed();
            }
            if self.repair {
                project.repair_volumes()?;
            }
            if !self.model_metadata.is_empty() {
                project
                    .documents_mut()
                    .model_metadata
                    .extend(self.model_metadata.iter().cloned());
            }
            // OrcaSlicer.cpp:4701 loads plates before transforms/orient/ensure_on_bed (:5067-5283).
            let saved_plates = (!arrange.0
                && (!self.transforms.is_empty() || orient.is_some() || self.ensure_on_bed))
                .then(|| plates::saved_plates(&project))
                .flatten();
            project.apply_cli_saved_transforms(None, &self.transforms)?;
            let image_changes = ImageChanges {
                selected: None,
                oriented: orient.is_some(),
                arranged: arrange.0,
                recoloured,
                regenerate_thumbnails,
            };
            let mut project = orient::apply(project, orient, arrange, (&preparation, overrides))?;
            if self.ensure_on_bed {
                project.ensure_import_objects_on_bed();
            }
            return export_saved(
                archive,
                self.filename,
                (&project, saved_plates),
                &preparation,
                SavedExportContext {
                    mesh_metadata: &self.model_metadata,
                    overrides,
                    image_changes,
                    min_save: self.min_save,
                    loaded_filament_count,
                },
            );
        }
        let filename = self
            .many
            .as_ref()
            .and_then(|many| many.first())
            .map_or(self.filename, |(_, name)| *name);
        let options = geometry::PlainLoadOptions {
            allow_rotations: arrange.2,
            arrange_disabled: arrange.1,
            align_to_y_axis: None,
            orient,
            repair: self.repair,
            transforms: &self.transforms,
            ensure_on_bed: self.ensure_on_bed,
        };
        let loaded = if let Some(many) = self.many.as_ref() {
            geometry::load_many_with_presets(many, options, &presets, overrides)?
        } else {
            geometry::load_with_presets(self.input, self.filename, options, &presets, overrides)?
        };
        let (objects, embedded, project_presets) =
            (loaded.objects, loaded.embedded, loaded.project_presets);
        // A plain `.3mf` with no embedded record (no settings member and
        // no root metadata) and no preset files completes an empty config
        // from defaults (OrcaSlicer.cpp:4255-4256 after the bbs_3mf.cpp:2042
        // branch is skipped); supplied presets and STL inputs keep the
        // CLI-preset path below.
        let defaults = embedded.is_none()
            && presets.settings.is_empty()
            && presets.filaments.is_empty()
            && filename.to_ascii_lowercase().ends_with(".3mf");
        let loaded_filament_count = presets
            .filaments
            .iter()
            .filter(|file| !file.json.is_empty())
            .count();
        let mut loaded_metadata = BTreeMap::new();
        let settings = match embedded {
            Some(embedded) => {
                loaded_metadata = embedded.metadata;
                match embedded.settings {
                    Some(settings) => project_settings::write_embedded(
                        settings,
                        embedded.bbl_family,
                        overrides,
                        loaded_filament_count,
                        uptodate,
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
                            0,
                            uptodate,
                        )?
                    }
                    None => project_settings::write(&presets)?,
                }
            }
            None if defaults => project_settings::write_embedded(
                crate::project::raw_settings::ProjectSettingsRaw::default(),
                false,
                overrides,
                0,
                uptodate,
            )?,
            None => project_settings::write(&presets)?,
        };
        loaded_metadata.extend(self.model_metadata.iter().cloned());
        let saved_plates = loaded.plates;
        write_package(
            &objects,
            (settings, &self.model_metadata),
            None,
            (
                &loaded_metadata,
                saved_plates,
                None,
                Vec::new(),
                Vec::new(),
                loaded.mesh_resources,
                None,
                None,
                project_presets,
                None,
            ),
            (None, self.min_save),
        )
    }
}

struct SavedExportContext<'a> {
    mesh_metadata: &'a [(String, String)],
    overrides: &'a ConfigOverrides,
    image_changes: ImageChanges,
    min_save: bool,
    loaded_filament_count: usize,
}

fn export_saved(
    archive: ProjectArchive<'_>,
    filename: &str,
    (project, saved_plates): (&crate::Project, Option<Vec<SavedPlate>>),
    preparation: &PreparationContext,
    context: SavedExportContext<'_>,
) -> Result<Vec<u8>, SliceError> {
    let raw = &project.documents().project_settings_raw;
    project.settings().validate_loaded_config(raw, true)?;
    let objects = project.objects();
    let refuse =
        || deferred("expected at least one saved plate and at least one ordinary part per object");
    if objects.is_empty() {
        return Err(refuse());
    }
    let (saved, extras) =
        geometry::from_saved_project_with_extras(archive, project, filename, false, true)?;
    let previews = PlateImages::keep(
        extras.previews,
        project.plates().len(),
        context.image_changes,
    );
    let auxiliary = extras.auxiliary;
    let raw = project_settings::saved_settings(
        project,
        preparation,
        context.overrides,
        context.loaded_filament_count,
    )?;
    let settings = project_settings::write_raw(&raw)?;
    // Without a loaded ID the writer uses the instance's ObjectBase ID
    // (bbs_3mf.cpp:8596–8601): the allocated label the importer counter
    // assigns in build order (ObjectIdCounter::model_read starts at 4, each
    // object adds 3, Model.hpp:582–588; the first instance allocates 8).
    // Only the first entry per object per plate carries a loaded label
    // upstream (`obj_inst_map.emplace`, bbs_3mf.cpp:5002, applied at
    // :2498; the loader mirrors this), so later instances of one object
    // emit their allocated label here too, not the saved identify ID.
    let saved_plates = match saved_plates {
        Some(saved_plates) => saved_plates,
        None => plates::saved_plates(project).ok_or_else(refuse)?,
    };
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
    let stored_members = crate::project::layer_height_profiles::stored_members(project.objects())?;
    write_package(
        &saved.objects,
        (settings, context.mesh_metadata),
        None,
        (
            &project.documents().model_metadata,
            saved_plates,
            Some(previews),
            auxiliary,
            stored_members,
            MeshResources::for_project(project, true),
            None,
            custom_gcodes,
            project.documents().project_presets.clone(),
            saved.cut_information,
        ),
        (None, context.min_save),
    )
}
