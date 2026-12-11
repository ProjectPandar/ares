use super::super::saved_assets::SavedArchiveExtras;
use super::super::{DEFAULT_SLICED_FILAMENT_MAP, SlicedMembers, deferred, geometry, invalid, xml};
use super::plate_maps::plate_maps;
use super::{PackageOptions, write_sliced_3mf_package};
use crate::{PresetCatalogHandle, ProcessedGCode, SliceError};

pub(super) fn sliced_member(
    processed: ProcessedGCode,
    archive: crate::SlicedArchive,
    (plate, first_print_object_id): (u32, u32),
    (full_saved_cli_slice, preserve_saved_plate_metadata, catalog): (
        bool,
        bool,
        Option<&PresetCatalogHandle>,
    ),
    previews: Option<super::super::PlatePreviews>,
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
    let sliced =
        SlicedMembers {
            plate,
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
            layer_height_profile: None,
            arranged: false,
        },
        SavedArchiveExtras::default(),
    )
}
