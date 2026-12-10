//! Single-plate sliced 3MF export: the CLI `--slice 1 --export-3mf` package (`OrcaSlicer.cpp:8383-8403`)
//! of a direct STL or a saved project, optionally as the `--min-save` print-job file
//! `Plater::send_gcode` also writes (`Plater.cpp:21240`).

use super::super::{ArchiveLimits, LoadedProfileProject, ProjectArchive};
use super::saved_assets::SavedArchiveExtras;

mod ids;

use super::{
    DEFAULT_SLICED_FILAMENT_MAP, MeshResources, SavedModel, Sliced, SlicedMembers, deferred,
    geometry, invalid, write_package, xml,
};
use crate::{
    CliUpwardMachine, ConfigOverrides, ConfigSubstitution, DirectProjectSliceRequest,
    GenerationMetadata, LoadSettingsRequest, NativeRefreshPresets, PresetCatalogHandle,
    ProcessedGCode, SliceError, SlicedPlate, SlicerContext, UpwardMachineSource,
    profiles::{ProjectPresetRefresh, RetainedConnectionFields},
    project_slice::SavedArchiveConfig,
};
pub use ids::print_object_id;
use ids::{forced_arrangement_original_model_ids, saved_print_object_id};

pub fn export_sliced_3mf(
    input: &[u8],
    filename: &str,
    mut processed: ProcessedGCode,
    first_print_object_id: u32,
    (min_save, catalog): (bool, Option<&PresetCatalogHandle>),
) -> Result<Vec<u8>, SliceError> {
    if filename.is_empty() || filename.contains(['/', '\\', '\0']) {
        return Err(invalid(
            "export requires a source filename without a directory",
        ));
    }
    let model = if let Some(archive) = processed.archive.as_mut()
        && let Some(model) = archive.stl_model.take()
    {
        if archive.filament_color.is_empty()
            && let Some(color) = processed.result.extruder_colors.first()
        {
            archive.filament_color.clone_from(color);
        }
        model
    } else if processed.archive.is_none() {
        return Err(invalid("sliced export requires captured plate data"));
    } else {
        if !filename.to_ascii_lowercase().ends_with(".3mf") {
            return Err(deferred(
                "sliced export requires a saved 3MF or a captured STL model",
            ));
        }
        geometry::load_saved(input, filename)?
    };
    write_sliced_3mf_package(
        model,
        processed,
        first_print_object_id,
        PackageOptions {
            min_save,
            full_saved_cli_slice: false,
            preserve_saved_plate_metadata: false,
            catalog,
            mesh_resources: None,
            arranged: false,
            stored_members: Vec::new(),
        },
        SavedArchiveExtras::default(),
    )
}

struct PackageOptions<'a> {
    min_save: bool,
    full_saved_cli_slice: bool,
    preserve_saved_plate_metadata: bool,
    catalog: Option<&'a PresetCatalogHandle>,
    mesh_resources: Option<MeshResources>,
    arranged: bool,
    stored_members: Vec<(String, Vec<u8>)>,
}

fn write_sliced_3mf_package(
    mut model: SavedModel,
    mut processed: ProcessedGCode,
    first_print_object_id: u32,
    PackageOptions {
        min_save,
        full_saved_cli_slice,
        preserve_saved_plate_metadata,
        catalog,
        mesh_resources,
        arranged,
        stored_members,
    }: PackageOptions<'_>,
    extras: SavedArchiveExtras,
) -> Result<Vec<u8>, SliceError> {
    let archive = processed
        .archive
        .take()
        .ok_or_else(|| invalid("sliced export requires captured plate data"))?;
    let mut identify_ids = vec![None; model.objects.len()];
    let mismatch = || invalid("captured plate does not match model objects");
    for object in &archive.objects {
        let id = identify_ids
            .get_mut(object.model_index)
            .ok_or_else(mismatch)?;
        if id.replace(object.identify_ids.clone()).is_some() {
            return Err(mismatch());
        }
    }
    if identify_ids
        .iter()
        .any(|ids| ids.as_ref().is_none_or(Vec::is_empty))
    {
        return Err(mismatch());
    }
    let filament_map = if full_saved_cli_slice {
        archive
            .saved_single_nozzle_filament_map
            .as_deref()
            .unwrap_or(DEFAULT_SLICED_FILAMENT_MAP)
    } else {
        DEFAULT_SLICED_FILAMENT_MAP
    };
    let slot = archive
        .saved_slot_projection
        .filter(|_| full_saved_cli_slice);
    let logical_filament = slot.map_or(0, |slot| slot.logical_filament);
    if arranged {
        // The saved model was built from the pre-arrangement project; the
        // sliced archive carries the arranged instance transforms.
        for object in &archive.objects {
            if object.instance_transforms.is_empty() {
                continue;
            }
            if model.objects[object.model_index].instances.len() != object.instance_transforms.len()
            {
                return Err(mismatch());
            }
            for (instance, transform) in model.objects[object.model_index]
                .instances
                .iter_mut()
                .zip(&object.instance_transforms)
            {
                instance.transform = *transform;
            }
        }
    }
    let sliced =
        SlicedMembers {
            plate: 1,
            object_ids: archive
                .objects
                .iter()
                .flat_map(|object| {
                    object.identify_ids.iter().enumerate().map(
                        move |(instance_index, identify_id)| {
                            (object.model_index, instance_index as u32, *identify_id)
                        },
                    )
                })
                .collect(),
            plate_json: xml::plate_json(&archive, first_print_object_id, logical_filament),
            slice_info: xml::slice_info(&archive, &processed, 1, filament_map, (slot, catalog))
                .into_bytes(),
            filament_map: filament_map.to_vec(),
            logical_filament,
            filament_maps: preserve_saved_plate_metadata.then(|| filament_map.to_vec()),
            gcode: processed.gcode,
            previews: extras.previews,
        };
    write_package(
        &model.objects,
        archive.project_settings,
        Some(Sliced {
            members: vec![sliced],
            skip_model: min_save,
            auxiliary: extras.auxiliary,
            mesh_resources,
        }),
        (
            model.orca_version.as_deref(),
            Vec::new(),
            &model.thumbnails,
            stored_members,
            None,
        ),
        None,
    )
}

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
    CliSavedSlicedProject::open(input, false, SavedArchiveConfig::Secure)?.export_inner(
        filename,
        min_save,
        (None, None, None, None),
        (context, None, gcode),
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
    pub fn admit(input: &'a [u8], allow_newer_file: bool) -> Result<Self, SliceError> {
        Self::open(input, !allow_newer_file, SavedArchiveConfig::Cli)
    }

    fn open(
        input: &'a [u8],
        check_version: bool,
        archive_config: SavedArchiveConfig,
    ) -> Result<Self, SliceError> {
        if input.is_empty() {
            return Err(SliceError::EmptyInput);
        }
        let mut archive = ProjectArchive::open(input, ArchiveLimits::PROJECT)?;
        let connection_fields = match archive_config {
            SavedArchiveConfig::Cli | SavedArchiveConfig::CliRefreshed => {
                RetainedConnectionFields::Preserve
            }
            SavedArchiveConfig::Secure => RetainedConnectionFields::Reset,
        };
        let loaded = LoadedProfileProject::open_from_archive(
            &mut archive,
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

    pub fn check_post_process(&self) -> Result<(), SliceError> {
        self.loaded.validate_post_process()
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
            min_save,
            (system_catalog, None, None, Some(upward)),
            (context, None, None),
        )
    }

    pub fn export_with_report(
        self,
        filename: &str,
        min_save: bool,
        (system_catalog, refresh, replacement, upward): (
            Option<&PresetCatalogHandle>,
            Option<&NativeRefreshPresets>,
            Option<SavedSlicedReplacement<'_>>,
            CliUpwardMachine<'_>,
        ),
        (context, plate): (SlicerContext<'_>, &mut SlicedPlate),
    ) -> Result<Vec<u8>, SliceError> {
        self.export_inner(
            filename,
            min_save,
            (system_catalog, refresh, replacement, Some(upward)),
            (context, Some(plate), None),
        )
    }

    fn export_inner(
        self,
        filename: &str,
        min_save: bool,
        (system_catalog, refresh, replacement, upward): (
            Option<&PresetCatalogHandle>,
            Option<&NativeRefreshPresets>,
            Option<SavedSlicedReplacement<'_>>,
            Option<CliUpwardMachine<'_>>,
        ),
        (context, plate, gcode): (SlicerContext<'_>, Option<&mut SlicedPlate>, Option<&[u8]>),
    ) -> Result<Vec<u8>, SliceError> {
        let Self {
            input,
            archive,
            loaded,
            archive_config,
        } = self;
        let selected_plate = 1_u32;
        let first_id = saved_print_object_id(loaded.project())
            .map_err(|detail| SliceError::InvalidInput(detail.into()))?
            + forced_arrangement_original_model_ids(context.cli_force_arrange);
        let full_saved_cli_slice = upward.is_some() && !min_save;
        // PartPlate.cpp:8480 carries the applied plate map into PlateData. The sliced archive
        // captures the same config vector for the model-settings writer.
        let preserve_saved_plate_metadata = full_saved_cli_slice
            && archive.paths().any(|path| {
                super::saved_assets::is_saved_sliced_member(path.as_str(), selected_plate)
            });
        let options = PackageOptions {
            min_save,
            full_saved_cli_slice,
            preserve_saved_plate_metadata,
            catalog: system_catalog,
            mesh_resources: full_saved_cli_slice
                .then(|| MeshResources::for_project(loaded.project(), false))
                .flatten(),
            arranged: context.cli_force_arrange,
            stored_members: crate::project::layer_height_profiles::write(
                loaded.project().objects(),
            )
            .into_iter()
            .chain(crate::project::brim_ear_points::write(
                loaded.project().objects(),
            ))
            .collect(),
        };
        let saved_model = geometry::from_saved_project_with_extras(
            archive,
            loaded.project(),
            filename,
            full_saved_cli_slice,
            false,
        );
        let refresh = refresh.map(|presets| ProjectPresetRefresh::native(presets, false));
        let mut processed = crate::project_slice::slice_loaded_project_plate_with_archive(
            (input, Box::new(loaded), archive_config),
            GenerationMetadata::default(),
            DirectProjectSliceRequest {
                plate: Some(selected_plate),
                overrides: &ConfigOverrides::default(),
                system_catalog,
            },
            (
                upward,
                refresh,
                replacement.map(|replacement| (filename, replacement)),
            ),
            (context, plate),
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
        let (model, extras) = saved_model?;
        if let Some(gcode) = gcode {
            processed.gcode = gcode.to_vec();
        }
        write_sliced_3mf_package(model, processed, first_id, options, extras)
    }
}
