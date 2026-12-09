//! Single-plate sliced 3MF export: the CLI `--slice 1 --export-3mf` package (`OrcaSlicer.cpp:8383-8403`)
//! of a direct STL or a saved project, optionally as the `--min-save` print-job file
//! `Plater::send_gcode` also writes (`Plater.cpp:21240`).

use super::super::{ArchiveLimits, LoadedProfileProject, ProjectArchive};
use super::saved_assets::SavedArchiveExtras;
use super::{
    DEFAULT_SLICED_FILAMENT_MAP, MeshResources, SavedModel, Sliced, SlicedMembers, deferred,
    geometry, invalid, write_package, xml,
};
use crate::{
    CliUpwardMachine, ConfigOverrides, ConfigSubstitution, DirectProjectSliceRequest,
    GenerationMetadata, LoadSettingsRequest, NativeRefreshPresets, PresetCatalogHandle,
    ProcessedGCode, Project, SliceError, SlicedPlate, SlicerContext, UpwardMachineSource,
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

struct PackageOptions<'a> {
    min_save: bool,
    full_saved_cli_slice: bool,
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
        plate: 1,
        object_ids: archive
            .objects
            .iter()
            .map(|object| (object.model_index, object.identify_id))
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
        (model.orca_version.as_deref(), None),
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

// OrcaSlicer.cpp:5627–5634 constructs `Model original_model` only in the forced arrange branch.
// Model.hpp:1752–1753 and :1605–1608 allocate its Model and ModelWipeTower IDs.
// Model.cpp:109–127,1267–1306 and Model.hpp:1253–1263,1548–1549 preserve copied IDs,
// so object, volume, and instance counts do not increase this allocation count.
fn forced_arrangement_original_model_ids(force_arrange: bool) -> u32 {
    if !force_arrange {
        return 0;
    }
    const MODEL_ID: u32 = 1;
    const WIPE_TOWER_ID: u32 = 1;
    MODEL_ID + WIPE_TOWER_ID
}

fn saved_print_object_id(project: &Project) -> Result<u32, &'static str> {
    if project.plates().len() != 1 {
        return Err("sliced export requires one saved plate");
    }
    let objects = project.objects();
    let mut volumes = 0;
    for object in objects {
        let [instance] = object.instances() else {
            return Err("sliced export requires one saved instance per object");
        };
        if !instance.printable()
            || object
                .volumes()
                .iter()
                .any(|volume| volume.volume_type() != crate::ProjectVolumeType::ModelPart)
        {
            return Err("sliced export requires printable instances of ordinary model parts");
        }
        volumes += object.volumes().len() as u32;
    }

    Ok(print_object_id(objects.len() as u32, volumes, true))
}

/// The CLI's first `PrintObject` ID after loading `objects` model objects with `volumes` volumes.
pub fn print_object_id(objects: u32, volumes: u32, saved: bool) -> u32 {
    // The direct STL path uses one fresh model object and one volume. The saved
    // path starts with the same ObjectBase allocation sequence.
    let model = 2; // Model + ModelWipeTower (Model.hpp:1704,1753).
    let config = 1; // ModelConfigObject (Model.hpp:86–104).
    let object = 1 + config + 1; // ModelObject + config + LayerHeightProfile (582–588).
    let instance = 1; // ModelInstance (1562–1567).
    let volume = 1 + config + 4 + 8; // ModelVolume, config and FacetsAnnotations (904–935).
    let input = 2 * model + (object + instance) * objects + volume * volumes;
    // The reader's return and the CLI vector insertion each construct a tower
    // but preserve the existing model ID (Model.cpp:489–516; OrcaSlicer.cpp:2008).
    let model_moves = 2;
    let print = 1 + model; // PrintBase and its private model (PrintBase.hpp:390,561).
    let initial_list = 3 + print; // PartPlateList and two PartPlates (PartPlate.cpp:5966–5995).
    let plate_preparation = if saved {
        1 + print // Replacement plate + Print (PartPlate.cpp:6589–6605).
    } else {
        2 // Two more model allocations are avoided when no saved plate is restored.
    };
    let slice_copy = model; // Default construct before copying IDs (OrcaSlicer.cpp:6466–6470).
    let print_object = 1; // Print::apply (PrintApply.cpp:1977).
    input + model_moves + initial_list + plate_preparation + slice_copy + print_object
}
