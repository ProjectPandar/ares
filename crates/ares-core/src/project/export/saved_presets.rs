use std::collections::BTreeMap;

use super::saved_assets::ImageChanges;
use super::{deferred, geometry, invalid, project_settings, write_package};
use crate::{
    CliSavedProjectTransform, ConfigOverrides, ConfigSubstitution, LoadSettingsRequest,
    NativeRefreshPresets, PresetCatalogHandle, Project, SliceError, UpwardMachineSource,
    options::flush_matrix,
    profiles::ProjectPresetRefresh,
    project::{ArchiveLimits, LoadedProfileProject, ProjectArchive},
};

/// CLI options and diagnostic sink for one unsliced saved-project export.
pub struct SavedExportOptions<'a> {
    pub uptodate: bool,
    pub skip_modified_gcodes: bool,
    pub orient: Option<crate::OrientationDiagnostic<'a>>,
    pub arrange: orient::ArrangeFlags,
    pub diagnostics: &'a mut Vec<crate::SavedProjectDiagnostic>,
    pub on_bed_reduction: Option<&'a dyn Fn([i32; 3], [i32; 3])>,
}

type ExportOptions<'a> = (
    bool,
    bool,
    Option<crate::OrientationDiagnostic<'a>>,
    orient::ArrangeFlags,
    Option<&'a dyn Fn([i32; 3], [i32; 3])>,
);

#[path = "saved_presets/options.rs"]
mod options;
#[path = "saved_presets/orient.rs"]
mod orient;
#[path = "saved_presets/plates.rs"]
mod plates;
#[path = "saved_presets/saved_export.rs"]
mod saved_export;
pub(in crate::project::export) use plates::saved_plates;
pub(crate) use plates::sliced_plate_instances;
pub(super) use plates::{assign_geometric, plate_maps};

fn log_bed_reduction(project: &mut crate::Project, callback: Option<&dyn Fn([i32; 3], [i32; 3])>) {
    let Some((old, new)) = project.take_pending_bed_reduction() else {
        return;
    };
    if let Some(callback) = callback {
        callback(old, new);
    }
}

/// Unsliced export input, with the first positional 3MF loaded before preset selection.
pub struct CliUnsliced3mf<'a> {
    input: &'a [u8],
    filename: &'a str,
    saved: Option<(ProjectArchive<'a>, Box<LoadedProfileProject>)>,
    many: Option<Vec<(&'a [u8], &'a str)>>,
    min_save: bool,
    enable_timelapse: bool,
    transforms: Vec<CliSavedProjectTransform>,
    ensure_on_bed: bool,
    model_metadata: Vec<(String, String)>,
    plate: Option<u32>,
    clone_objects: Vec<i32>,
    load_filament_ids: Vec<i32>,
    repetitions: i32,
    stop_after_validation: bool,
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
    let has_model_settings = !archive
        .matching_entries("Metadata/model_settings.config")
        .is_empty();
    if !has_model_settings && !crate::project::is_bbl_family_3mf_input(input) {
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
            min_save: false,
            enable_timelapse: false,
            transforms: Vec::new(),
            ensure_on_bed: false,
            model_metadata: Vec::new(),
            plate: None,
            clone_objects: Vec::new(),
            load_filament_ids: Vec::new(),
            repetitions: 1,
            stop_after_validation: false,
        })
    }

    /// Filter a saved/plain 3MF like `Model::read_from_file(..., plate_id)`.
    pub fn with_plate(mut self, plate: Option<u32>) -> Self {
        self.plate = plate.filter(|&plate| plate > 0);
        self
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
                && !lower.ends_with(".drc")
            {
                return Err(deferred("expected an STL, OBJ, AMF, DRC, or 3MF"));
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
            min_save: false,
            enable_timelapse: false,
            transforms: Vec::new(),
            ensure_on_bed: false,
            model_metadata: Vec::new(),
            plate: None,
            clone_objects: Vec::new(),
            load_filament_ids: Vec::new(),
            repetitions: 1,
            stop_after_validation: false,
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
                (false, false, false, None, None),
                None,
            ),
        )
    }

    /// Apply explicit CLI config overrides after saved preset composition.
    pub fn export_with_refresh_and_overrides(
        self,
        presets: (LoadSettingsRequest<'_>, &ConfigOverrides),
        refresh: Option<&NativeRefreshPresets>,
        catalog: Option<&PresetCatalogHandle>,
        flags: ExportOptions<'_>,
    ) -> Result<Vec<u8>, SliceError> {
        let mut diagnostics = Vec::new();
        self.export_with_refresh_and_overrides_diagnostics(
            presets,
            refresh,
            catalog,
            SavedExportOptions {
                uptodate: flags.0,
                skip_modified_gcodes: flags.1,
                orient: flags.2,
                arrange: flags.3,
                diagnostics: &mut diagnostics,
                on_bed_reduction: flags.4,
            },
        )
    }

    pub fn export_with_refresh_and_overrides_diagnostics(
        mut self,
        (presets, overrides): (LoadSettingsRequest<'_>, &ConfigOverrides),
        refresh: Option<&NativeRefreshPresets>,
        catalog: Option<&PresetCatalogHandle>,
        options: SavedExportOptions<'_>,
    ) -> Result<Vec<u8>, SliceError> {
        let SavedExportOptions {
            uptodate,
            skip_modified_gcodes,
            orient,
            arrange,
            diagnostics,
            on_bed_reduction,
        } = options;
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
            // OrcaSlicer.cpp:3512 refreshes a project without settings, too.
            let no_presets = NativeRefreshPresets::default();
            let refresh = refresh.or(
                (uptodate && catalog.is_none() && loaded.is_bbl_family_3mf())
                    .then_some(&no_presets),
            );
            let retained = refresh.map(|presets| {
                ProjectPresetRefresh::native(presets, skip_modified_gcodes)
                    .with_cli_uptodate(uptodate)
            });
            let first_input = self
                .many
                .as_ref()
                .and_then(|many| many.first())
                .map_or(self.input, |(bytes, _)| *bytes);
            let (mut project, preparation) = crate::profiles::project_for_3mf_export(
                (first_input, &presets, overrides),
                loaded,
                retained,
                (catalog, uptodate, self.enable_timelapse),
            )?;
            if let Err(error) = project
                .settings()
                .validate_loaded_config(&project.documents().project_settings_raw, true)
            {
                log_bed_reduction(&mut project, on_bed_reduction);
                return Err(error);
            }
            if self.stop_after_validation {
                log_bed_reduction(&mut project, on_bed_reduction);
                return Err(SliceError::CliValidationComplete);
            }
            if let Err(error) = project.admit_cli_repetitions(self.repetitions, self.plate) {
                log_bed_reduction(&mut project, on_bed_reduction);
                return Err(error);
            }
            if self.many.is_none() {
                return self.finish_single_saved(
                    (archive, project, is_bbl_family),
                    &preparation,
                    (overrides, loaded_filament_count, diagnostics),
                    (orient, arrange, recoloured, regenerate_thumbnails),
                );
            }
            // OrcaSlicer.cpp:1767-1896,3167-3200: a leading saved 3MF supplies
            // the composed project settings and system-preset fills even when
            // trailing STL/plain inputs follow.
            diagnostics.extend(project.take_saved_project_load_events());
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
        let options = geometry::PlainLoadOptions {
            allow_rotations: arrange.2,
            arrange_forced: arrange.0,
            arrange_disabled: arrange.1,
            align_to_y_axis: arrange.4,
            allow_multicolor_oneplate: arrange.3,
            orient,
            transforms: &self.transforms,
            ensure_on_bed: self.ensure_on_bed,
            uptodate,
            repetitions: self.repetitions,
            plate: self.plate,
            clone_objects: &self.clone_objects,
            load_filament_ids: &self.load_filament_ids,
        };
        let mut loaded = if let Some(many) = self.many.as_ref() {
            geometry::load_many_with_presets(many, options, &presets, overrides)?
        } else {
            geometry::load_with_presets(self.input, self.filename, options, &presets, overrides)?
        };
        diagnostics.extend(std::mem::take(&mut loaded.diagnostics));
        let embedded_palette = loaded
            .embedded
            .as_ref()
            .is_some_and(|entry| entry.settings.is_some());
        let (objects, project_presets, writer_members) = (
            loaded.objects,
            loaded.project_presets,
            loaded.writer_members,
        );
        if saved_settings.is_none() && !embedded_palette {
            diagnostics.extend(Project::cli_palette_diagnostics_for_settings(
                presets.settings,
                presets.filaments,
                presets.loaded_sources,
                overrides,
            )?);
        }
        let (embedded, bbl_family, mut loaded_metadata) = match loaded.embedded {
            Some(embedded) => (embedded.settings, embedded.bbl_family, embedded.metadata),
            None => (None, false, BTreeMap::new()),
        };
        // Without a settings member (bbs_3mf.cpp:2042) and preset files the
        // empty config is completed from defaults (OrcaSlicer.cpp:4255-4256).
        let settings = match saved_settings.or(loaded.settings) {
            Some(settings) => settings,
            None => project_settings::write_embedded(
                embedded.unwrap_or_default(),
                bbl_family,
                overrides,
                loaded_filament_count,
                uptodate,
            )?,
        };
        loaded_metadata.extend(self.model_metadata.iter().cloned());
        let saved_plates = loaded.plates;
        let bytes = write_package(
            &objects,
            (settings, &self.model_metadata),
            None,
            (
                &loaded_metadata,
                saved_plates,
                None,
                &[],
                writer_members.stored_members,
                loaded.mesh_resources,
                None,
                writer_members.custom_gcodes,
                project_presets,
                writer_members.cut_information,
            ),
            (
                None,
                self.min_save,
                true,
                crate::project::export::ProjectExportMode::Project,
            ),
        )?;
        Ok(bytes)
    }

    fn finish_single_saved(
        &self,
        (archive, mut project, is_bbl_family): (ProjectArchive<'a>, crate::Project, bool),
        preparation: &crate::options::flush_matrix::PreparationContext,
        (overrides, loaded_filament_count, diagnostics): (
            &ConfigOverrides,
            usize,
            &mut Vec<crate::SavedProjectDiagnostic>,
        ),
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
        diagnostics.extend(project.take_saved_project_load_events());
        project.apply_cli_saved_transforms_checked(self.plate, &self.transforms)?;
        if !self
            .transforms
            .iter()
            .any(|transform| matches!(transform, crate::CliSavedProjectTransform::Repetitions(_)))
        {
            project.admit_cli_repetitions(self.repetitions, self.plate)?;
        }
        let image_changes = ImageChanges {
            selected: None,
            oriented: orient.is_some(),
            arranged: arrange.0,
            recoloured,
            regenerate_thumbnails,
        };
        let mut project = orient::apply(project, orient, arrange, (preparation, overrides))?;
        if self.ensure_on_bed {
            project.ensure_import_objects_on_bed();
        }
        let bytes = saved_export::export_saved(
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
        )?;
        Ok(bytes)
    }
}
