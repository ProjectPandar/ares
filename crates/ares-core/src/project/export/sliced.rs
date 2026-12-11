//! Sliced 3MF export (`OrcaSlicer.cpp:8383–8405`).

use super::super::{ArchiveLimits, LoadedProfileProject, ProjectArchive};
use super::saved_assets::SavedArchiveExtras;
use super::{
    DEFAULT_SLICED_FILAMENT_MAP, MeshResources, SavedModel, Sliced, SlicedMembers, deferred,
    geometry, invalid, orca_tag, write_package, xml,
};
use crate::{
    CliUpwardMachine, ConfigOverrides, ConfigSubstitution, DirectProjectSliceRequest,
    GenerationMetadata, LoadSettingsRequest, NativeRefreshPresets, PresetCatalogHandle,
    ProcessedGCode, SliceError, SlicedPlate, SlicerContext, UpwardMachineSource,
    profiles::{ProjectPresetRefresh, RetainedConnectionFields},
    project_slice::SavedArchiveConfig,
};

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
        },
        SavedArchiveExtras::default(),
    )
}

mod object_ids;
mod plate_maps;
mod selection;

use plate_maps::plate_maps;

pub use object_ids::print_object_id;
use object_ids::saved_print_object_id;

struct PackageOptions<'a> {
    min_save: bool,
    full_saved_cli_slice: bool,
    // The loaded archive already carries sliced plate members and Native
    // re-emits the applied plate map for them (`bbs_3mf.cpp:8512-8515`);
    // unsliced inputs stay silent. See `plate_maps`.
    preserve_saved_plate_metadata: bool,
    catalog: Option<&'a PresetCatalogHandle>,
    mesh_resources: Option<MeshResources>,
}

fn write_sliced_3mf_package(
    model: SavedModel,
    mut processed: ProcessedGCode,
    first_print_object_id: u32,
    PackageOptions {
        min_save,
        full_saved_cli_slice,
        preserve_saved_plate_metadata,
        catalog,
        mesh_resources,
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
        if id.replace(object.identify_id).is_some() {
            return Err(mismatch());
        }
    }
    if identify_ids.iter().any(Option::is_none) {
        return Err(mismatch());
    }
    let (settings, sliced) = sliced_member(
        processed,
        archive,
        (1, first_print_object_id),
        (full_saved_cli_slice, preserve_saved_plate_metadata, catalog),
        extras.previews,
    );
    write_package(
        &model.objects,
        settings,
        Some(Sliced {
            members: vec![sliced],
            plate_count: None,
            custom_gcodes: None,
            cover_targets: Default::default(),
            skip_model: min_save,
            auxiliary: extras.auxiliary,
            mesh_resources,
        }),
        (
            &orca_tag(model.orca_version.as_deref()),
            None,
            None,
            (None, None),
        ),
        None,
    )
}

fn sliced_member(
    processed: ProcessedGCode,
    archive: crate::SlicedArchive,
    (plate, first_print_object_id): (u32, u32),
    (full_saved_cli_slice, preserve_saved_plate_metadata, catalog): (
        bool,
        bool,
        Option<&PresetCatalogHandle>,
    ),
    previews: Option<super::PlatePreviews>,
) -> (Vec<u8>, SlicedMembers) {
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
    let sliced = SlicedMembers {
        plate,
        object_ids: archive
            .objects
            .iter()
            .map(|object| (object.model_index, object.identify_id))
            .collect(),
        plate_json: xml::plate_json(&archive, first_print_object_id, logical_filament),
        slice_info: xml::slice_info(&archive, &processed, plate, filament_map, (slot, catalog))
            .into_bytes(),
        filament_map: filament_map.to_vec(),
        logical_filament,
        filament_maps: plate_maps(preserve_saved_plate_metadata, filament_map, &archive),
        gcode: processed.gcode,
        previews,
    };
    (archive.project_settings, sliced)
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
        (selection, context, completed): (i32, SlicerContext<'_>, &mut Vec<(u32, SlicedPlate)>),
    ) -> Result<Vec<u8>, SliceError> {
        if !min_save
            && replacement.is_none()
            && (selection != 1 || self.loaded.project().plates().len() > 1)
        {
            return self.export_selection(
                filename,
                selection,
                (system_catalog, refresh, upward),
                (context, completed),
            );
        }
        let mut plate = SlicedPlate::default();
        let result = self.export_inner(
            filename,
            min_save,
            (system_catalog, refresh, replacement, Some(upward)),
            (context, Some(&mut plate), None),
        )?;
        completed.push((1, plate));
        Ok(result)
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
        let first_id = saved_print_object_id(loaded.project())
            .map_err(|detail| SliceError::InvalidInput(detail.into()))?
            + u32::from(context.cli_force_arrange) * 2;
        let full_saved_cli_slice = upward.is_some() && !min_save;
        // PartPlate.cpp:8480 carries the applied plate map into PlateData;
        // the sliced archive captures the same config vector for the
        // model-settings writer (`bbs_3mf.cpp:8512-8515`).
        let preserve_saved_plate_metadata = full_saved_cli_slice
            && archive
                .paths()
                .any(|path| super::saved_assets::is_saved_sliced_member(path.as_str(), 1));
        let options = PackageOptions {
            min_save,
            full_saved_cli_slice,
            preserve_saved_plate_metadata,
            catalog: system_catalog,
            mesh_resources: full_saved_cli_slice
                .then(|| MeshResources::for_project(loaded.project()))
                .flatten(),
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
                plate: Some(1),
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
