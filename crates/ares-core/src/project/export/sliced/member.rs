use super::super::{DEFAULT_SLICED_FILAMENT_MAP, SlicedMembers, xml};
use super::plate_maps::plate_maps;
use crate::{PresetCatalogHandle, ProcessedGCode};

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
