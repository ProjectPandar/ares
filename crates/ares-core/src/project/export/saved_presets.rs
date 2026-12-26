use std::collections::BTreeMap;

use super::saved_assets::ImageChanges;
use super::{deferred, geometry, invalid, project_settings, write_package};
use crate::{
    CliSavedProjectTransform, ConfigOverrides, ConfigSubstitution, LoadSettingsRequest,
    NativeRefreshPresets, PresetCatalogHandle, SliceError, UpwardMachineSource,
    options::flush_matrix,
    profiles::ProjectPresetRefresh,
    project::{ArchiveLimits, LoadedProfileProject, ProjectArchive},
};

#[path = "saved_presets/options.rs"]
mod options;
#[path = "saved_presets/orient.rs"]
mod orient;
#[path = "saved_presets/plates.rs"]
mod plates;
#[path = "saved_presets/saved_export.rs"]
mod saved_export;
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
    enable_timelapse: bool,
    transforms: Vec<CliSavedProjectTransform>,
    ensure_on_bed: bool,
    model_metadata: Vec<(String, String)>,
}

fn open_saved<'a>(
    input: &'a [u8],
    filename: &'a str,
) -> Result<Option<(ProjectArchive<'a>, Box<LoadedProfileProject>)>, SliceError> {
    if !filename.to_ascii_lowercase().ends_with(".3mf") {
        return Ok(None);
    }
    let mut archive =
        ProjectArchive::open(input, ArchiveLimits::PROJECT).map_err(SliceError::model_read)?;
    if !archive
        .paths()
        .any(|path| path.as_str() == "Metadata/model_settings.config")
    {
        return Ok(None);
    }
    let loaded = LoadedProfileProject::open_for_export(&mut archive, filename)?;
    Ok(Some((archive, Box::new(loaded))))
}

impl<'a> CliUnsliced3mf<'a> {
    pub fn admit(input: &'a [u8], filename: &'a str) -> Result<Self, SliceError> {
        if filename.is_empty() || filename.contains(['/', '\\', '\0']) {
            return Err(invalid(
                "export requires a source filename without a directory",
            ));
        }
        let saved = open_saved(input, filename)?;
        Ok(Self {
            input,
            filename,
            saved,
            many: None,
            repair: false,
            min_save: false,
            enable_timelapse: false,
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
            let lower = filename.to_ascii_lowercase();
            if !lower.ends_with(".3mf")
                && !lower.ends_with(".stl")
                && !lower.ends_with(".obj")
                && !lower.ends_with(".amf")
            {
                return Err(deferred("expected an STL, OBJ, AMF, or 3MF"));
            }
        }
        // OrcaSlicer.cpp:1767-1896 captures the first 3MF's embedded config and
        // system preset names even when trailing STL/plain inputs follow.
        let mut saved = open_saved(inputs[0].0, inputs[0].1)?;
        if inputs.len() > 1
            && let Some((_, loaded)) = saved.as_mut()
        {
            // OrcaSlicer.cpp:1740 resets `is_bbl_3mf = false` on trailing inputs,
            // skipping filament catalog refresh (`:2793`) while retaining system
            // printer/process defaults (`:3167-3200`).
            loaded.project_mut().clear_cli_bbl_3mf();
        }
        Ok(Self {
            input: &[],
            filename: "",
            saved,
            many: Some(inputs.to_vec()),
            repair: false,
            min_save: false,
            enable_timelapse: false,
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
        mut self,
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
        let loaded_filament_count = presets
            .filaments
            .iter()
            .filter(|file| !file.json.is_empty())
            .count();
        let saved_settings = if let Some((archive, mut loaded)) = self.saved.take() {
            let is_bbl_family = loaded.is_bbl_family_3mf();
            if uptodate && !is_bbl_family {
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
            let first_input = self
                .many
                .as_ref()
                .and_then(|many| many.first())
                .map_or(self.input, |(bytes, _)| *bytes);
            let (project, preparation) = crate::profiles::project_for_3mf_export(
                (first_input, &presets, overrides),
                loaded,
                retained,
                (catalog, uptodate, self.enable_timelapse),
            )?;
            if self.many.is_none() {
                return self.finish_single_saved(
                    (archive, project, is_bbl_family),
                    &preparation,
                    (overrides, loaded_filament_count),
                    (orient, arrange, recoloured, regenerate_thumbnails),
                );
            }
            // OrcaSlicer.cpp:1767-1896,3167-3200: a leading saved 3MF supplies
            // the composed project settings and system-preset fills even when
            // trailing STL/plain inputs follow.
            let raw = project_settings::saved_settings(
                &project,
                &preparation,
                overrides,
                loaded_filament_count,
            )?;
            Some(project_settings::write_raw(&raw)?)
        } else {
            None
        };
        let filename = self
            .many
            .as_ref()
            .and_then(|many| many.first())
            .map_or(self.filename, |(_, name)| *name);
        let options = geometry::PlainLoadOptions {
            allow_rotations: arrange.2,
            arrange_forced: arrange.0,
            arrange_disabled: arrange.1,
            align_to_y_axis: None,
            allow_multicolor_oneplate: arrange.3,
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
        let has_3mf = self.many.as_ref().map_or_else(
            || filename.to_ascii_lowercase().ends_with(".3mf"),
            |many| {
                many.iter()
                    .any(|(_, name)| name.to_ascii_lowercase().ends_with(".3mf"))
            },
        );
        let defaults = embedded.is_none()
            && presets.settings.is_empty()
            && presets.filaments.is_empty()
            && has_3mf;
        let (settings, mut loaded_metadata) = match saved_settings {
            Some(settings) => (settings, BTreeMap::new()),
            None => resolve_plain_settings(
                embedded,
                defaults,
                (&presets, overrides),
                (loaded_filament_count, uptodate),
            )?,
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

    fn finish_single_saved(
        &self,
        (archive, mut project, is_bbl_family): (ProjectArchive<'a>, crate::Project, bool),
        preparation: &crate::options::flush_matrix::PreparationContext,
        (overrides, loaded_filament_count): (&ConfigOverrides, usize),
        (orient, arrange, recoloured, regenerate_thumbnails): (
            Option<crate::OrientationDiagnostic<'_>>,
            orient::ArrangeFlags,
            bool,
            bool,
        ),
    ) -> Result<Vec<u8>, SliceError> {
        if !is_bbl_family {
            // OrcaSlicer.cpp:1978 grounds non-BBL 3MF objects onto the bed at load.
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
        project.apply_cli_saved_transforms(None, &self.transforms)?;
        let image_changes = ImageChanges {
            selected: None,
            oriented: orient.is_some(),
            arranged: arrange.0,
            recoloured,
            regenerate_thumbnails,
        };
        let (mut project, saved_plates) =
            orient::apply(project, orient, arrange, (preparation, overrides))?;
        if self.ensure_on_bed {
            project.ensure_import_objects_on_bed();
        }
        saved_export::export_saved(
            (archive, self.filename),
            (&project, saved_plates),
            preparation,
            saved_export::SavedExportContext {
                mesh_metadata: &self.model_metadata,
                overrides,
                image_changes,
                min_save: self.min_save,
                loaded_filament_count,
            },
        )
    }
}

fn resolve_plain_settings(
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
