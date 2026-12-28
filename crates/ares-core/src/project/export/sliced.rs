//! Sliced 3MF export (`OrcaSlicer.cpp:8383–8405`).
mod bbl;
use super::super::{ArchiveLimits, LoadedProfileProject, ProjectArchive};
pub(super) use member::sliced_member;

mod admit;
mod records;
mod repair;
use super::{EffectivePlate, MeshResources, Sliced, deferred, geometry, invalid, write_package};
use crate::{
    CliPlateFailure, CliPlateFailureKind, CliUpwardMachine, ConfigOverrides, ConfigSubstitution,
    DirectProjectSliceRequest, GenerationMetadata, LoadSettingsRequest, NativeRefreshPresets,
    PresetCatalogHandle, SliceError, SlicedPlate, SlicerContext, UpwardMachineSource,
    options::flush_matrix,
    profiles::{ProjectPresetRefresh, RetainedConnectionFields},
    project::export::saved_assets::ImageChanges,
    project_slice::SavedArchiveConfig,
};

pub use member::export_sliced_3mf;

pub(crate) mod custom_gcodes;
mod member;
mod object_ids;
mod placed;
mod plate_maps;
mod repetitions;
mod selection;

pub(super) use object_ids::arranged_plate_object_offset;
pub use object_ids::print_object_id;
use object_ids::{arranges, saved_print_object_id};

mod options;
mod package;
use options::{PackageOptions, transformed_export_project};
use package::write_sliced_3mf_package;
use repetitions::{Repetitions, next_backup_id, sort_objects};

/// Single-open saved 3MF slice + export: opens the source archive once to validate
/// the saved object layout, extract geometry for export, and slice plate 1; `min_save`
/// adds `SaveStrategy::SkipModel`.
pub async fn export_saved_sliced_3mf(
    input: &[u8],
    filename: &str,
    min_save: bool,
    context: SlicerContext<'_>,
) -> Result<Vec<u8>, SliceError> {
    export_saved_sliced_3mf_with_gcode(input, filename, min_save, context, None).await
}

pub async fn export_saved_sliced_3mf_with_gcode(
    input: &[u8],
    filename: &str,
    min_save: bool,
    context: SlicerContext<'_>,
    gcode: Option<&[u8]>,
) -> Result<Vec<u8>, SliceError> {
    CliSavedSlicedProject::open(input, "", false, SavedArchiveConfig::Secure)?.export_inner(
        filename,
        (min_save, Some(1)),
        (None, None, None, None),
        (context, None, gcode, &ConfigOverrides::default(), None),
    )
}

/// An admitted saved archive. The CLI resolves the original machine resources before slicing
/// without reopening the archive or making the core resolve filesystem paths.
pub struct CliSavedSlicedProject<'a> {
    input: &'a [u8],
    archive: ProjectArchive<'a>,
    loaded: LoadedProfileProject,
    archive_config: SavedArchiveConfig,
}

/// An explicit preset overlay and the CLI policy for its retained kinds.
pub struct SavedSlicedReplacement<'a> {
    pub presets: LoadSettingsRequest<'a>,
    pub uptodate: bool,
}

impl<'a> CliSavedSlicedProject<'a> {
    fn open(
        input: &'a [u8],
        filename: &str,
        check_version: bool,
        archive_config: SavedArchiveConfig,
    ) -> Result<Self, SliceError> {
        if input.is_empty() {
            return Err(SliceError::model_read(SliceError::EmptyInput));
        }
        let mut archive =
            ProjectArchive::open(input, ArchiveLimits::PROJECT).map_err(SliceError::model_read)?;
        let connection_fields = match archive_config {
            SavedArchiveConfig::Cli | SavedArchiveConfig::CliRefreshed => {
                RetainedConnectionFields::Preserve
            }
            SavedArchiveConfig::Secure => RetainedConnectionFields::Reset,
        };
        let loaded = LoadedProfileProject::open_from_archive(
            &mut archive,
            filename,
            check_version,
            connection_fields,
        )?;
        Ok(Self {
            input,
            archive,
            loaded,
            archive_config,
        })
    }

    pub fn substitutions(&self) -> &[ConfigSubstitution] {
        self.loaded.substitutions()
    }

    pub fn take_upward_source(&mut self) -> Result<Option<UpwardMachineSource>, SliceError> {
        self.loaded.take_upward_source()
    }

    pub fn export(
        self,
        filename: &str,
        min_save: bool,
        (system_catalog, upward): (Option<&PresetCatalogHandle>, CliUpwardMachine<'_>),
        context: SlicerContext<'_>,
    ) -> Result<Vec<u8>, SliceError> {
        self.export_inner(
            filename,
            (min_save, Some(1)),
            (system_catalog, None, None, Some(upward)),
            (context, None, None, &ConfigOverrides::default(), None),
        )
    }

    pub fn export_with_report(
        self,
        (filename, min_save): (&str, bool),
        (system_catalog, refresh, replacement, upward): (
            Option<&PresetCatalogHandle>,
            Option<&NativeRefreshPresets>,
            Option<SavedSlicedReplacement<'_>>,
            CliUpwardMachine<'_>,
        ),
        (selection, context, completed, overrides): (
            i32,
            SlicerContext<'_>,
            &mut Vec<(u32, SlicedPlate)>,
            &ConfigOverrides,
        ),
        publish: impl Fn(u32, &[u8], Option<&[u8]>, &SlicedPlate) -> Result<(), SliceError>,
    ) -> Result<Vec<u8>, CliPlateFailure> {
        if options::uses_selection(
            replacement.is_some(),
            selection,
            self.loaded.project().plates().len(),
            context.cli_repetitions > 1,
        ) {
            return self.export_selection(
                filename,
                (selection, min_save),
                (system_catalog, refresh, replacement, upward),
                (context, completed, overrides, &publish),
            );
        }
        let mut plate = SlicedPlate::default();
        let result = match self.export_inner(
            filename,
            (min_save, (selection != 0).then_some(1)),
            (system_catalog, refresh, replacement, Some(upward)),
            (context, Some(&mut plate), None, overrides, Some(&publish)),
        ) {
            Ok(result) => result,
            Err(error) => {
                return Err(CliPlateFailure {
                    kind: CliPlateFailureKind::Slice(Box::new(error)),
                    plate: 1,
                    report: Box::new(plate),
                });
            }
        };
        completed.push((1, plate));
        Ok(result)
    }

    fn export_inner(
        self,
        filename: &str,
        (min_save, selected): (bool, Option<u32>),
        (system_catalog, refresh, replacement, upward): (
            Option<&PresetCatalogHandle>,
            Option<&NativeRefreshPresets>,
            Option<SavedSlicedReplacement<'_>>,
            Option<CliUpwardMachine<'_>>,
        ),
        (context, mut plate, gcode, overrides, publish): (
            SlicerContext<'_>,
            Option<&mut SlicedPlate>,
            Option<&[u8]>,
            &ConfigOverrides,
            Option<selection::PlateWriter<'_>>,
        ),
    ) -> Result<Vec<u8>, SliceError> {
        let Self {
            input,
            archive,
            loaded,
            archive_config,
        } = self;
        let cli_slice = upward.is_some();
        let full_saved_cli_slice = cli_slice && !min_save;
        let plate_members = full_saved_cli_slice
            && replacement.is_none()
            && !context.cli_arrange.forced()
            && context.cli_saved_transforms().is_empty();
        // `write_sliced_3mf_package` adds `arranged_plate_object_offset(arranged)`
        // (`OrcaSlicer.cpp:5619-5627`) for both forced and automatic non-BBL arrange.
        let transformed = transformed_export_project(loaded.project(), &context, Some(1))?;
        let first_id = saved_print_object_id(
            transformed.as_ref().unwrap_or(loaded.project()),
            plate_members,
        )
        .map_err(|detail| SliceError::InvalidInput(detail.into()))?;
        // PartPlate.cpp:8480 carries the applied plate map into PlateData;
        // the sliced archive captures the same config vector for the
        // model-settings writer (`bbs_3mf.cpp:8512-8515`).
        let preserve_saved_plate_metadata = full_saved_cli_slice
            && archive
                .paths()
                .any(|path| super::saved_assets::is_saved_sliced_member(path.as_str(), 1));
        let repetitions = Repetitions::new(loaded.project(), 1, &context);
        let first_id = first_id + repetitions.as_ref().map_or(0, Repetitions::object_ids);
        let copy_backup_id = repetitions
            .as_ref()
            .map(|_| next_backup_id(loaded.project()));
        let mut options = PackageOptions {
            min_save,
            full_saved_cli_slice,
            preserve_saved_plate_metadata,
            model_metadata: context.model_metadata().to_vec(),
            catalog: system_catalog,
            mesh_resources: None,
            image_changes: ImageChanges {
                selected,
                oriented: context.cli_orient,
                arranged: arranges(loaded.is_bbl_family_3mf(), context.cli_arrange)
                    || repetitions.is_some(),
                recoloured: flush_matrix::recoloured(loaded.project(), overrides)?,
                regenerate_thumbnails: loaded.project().is_pre_1_5_9_project(),
            },
            stored_members: Vec::new(),
            plate_settings: EffectivePlate::for_project(loaded.project(), overrides),
            custom_gcodes: None,
            plate_count: (!loaded.project().plates().is_empty())
                .then_some(loaded.project().plates().len()),
            clear_unarranged_plate_instances: loaded.project().plates().is_empty(),
        };
        let mut placed = repetitions
            .as_ref()
            .map_or(loaded.project(), |copies| &copies.project)
            .copy_for_slice();
        let saved_model = geometry::from_saved_project_with_extras(
            archive,
            transformed.as_ref().unwrap_or(loaded.project()),
            filename,
            full_saved_cli_slice,
            false,
        );
        let refresh = refresh
            .map(|presets| ProjectPresetRefresh::native(presets, context.skip_modified_gcodes()));
        let mut processed = crate::project_slice::slice_loaded_project_plate_with_archive(
            (input, Box::new(loaded), archive_config, plate_members),
            GenerationMetadata::default(),
            DirectProjectSliceRequest {
                plate: selected,
                overrides,
                system_catalog,
            },
            (
                upward,
                refresh,
                replacement.map(|replacement| (filename, replacement)),
            ),
            (
                context.with_cli_load_placement(cli_slice),
                plate.as_deref_mut(),
            ),
        )?;
        if filename.is_empty() || filename.contains(['/', '\\', '\0']) {
            return Err(invalid(
                "export requires a source filename without a directory",
            ));
        }
        if !filename.to_ascii_lowercase().ends_with(".3mf") {
            return Err(deferred(
                "sliced export requires a saved 3MF or a captured STL model",
            ));
        }
        options.custom_gcodes = processed.archive.as_ref().and_then(|archive| {
            let (plates, pause, template) = &archive.custom_gcodes;
            custom_gcodes::write_for_archive(
                plates,
                (pause, template),
                Some(archive.project_settings.as_slice()),
            )
        });
        let (mut model, extras) = saved_model?;
        if let Some(copies) = &repetitions {
            copies.append_to(&mut model);
        }
        if let Some(archive) = &processed.archive {
            options.stored_members = sort_objects(
                &mut placed,
                &mut model,
                &archive.model_order,
                copy_backup_id,
            )?;
        }
        if full_saved_cli_slice {
            options.mesh_resources = MeshResources::for_project(&placed, true);
        }
        member::apply_archive_transforms(&mut model, processed.archive.as_ref());
        if let Some(gcode) = gcode {
            processed.gcode = gcode.to_vec();
        }
        if let (Some(publish), Some(plate)) = (publish, plate) {
            let statistics = processed
                .archive
                .as_ref()
                .and_then(|archive| archive.statistics.as_deref());
            publish(1, &processed.gcode, statistics, plate)?;
        }
        write_sliced_3mf_package(model, processed, first_id, options, extras)
    }
}
