use super::super::saved_assets::SavedArchiveExtras;
use super::super::{
    DEFAULT_SLICED_FILAMENT_MAP, EffectivePlate, SlicedMembers, deferred, geometry, invalid, xml,
};
use super::plate_maps::plate_maps;
use super::{PackageOptions, write_sliced_3mf_package};
use crate::{PresetCatalogHandle, ProcessedGCode, SliceError};

pub(super) fn sliced_member(
    processed: ProcessedGCode,
    archive: crate::SlicedArchive,
    (plate, first_print_object_id): (u32, u32),
    (full_saved_cli_slice, preserve_saved_plate_metadata, catalog, plate_setting): (
        bool,
        bool,
        Option<&PresetCatalogHandle>,
        Option<&EffectivePlate>,
    ),
    previews: Option<super::super::PlatePreviews>,
) -> Result<(Vec<u8>, SlicedMembers), crate::SliceError> {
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
        object_ids: super::records::sorted_object_ids(&archive.objects)?,
        plate_json: xml::plate_json(
            &archive,
            first_print_object_id,
            logical_filament,
            plate_setting,
        ),
        slice_info: xml::slice_info(&archive, &processed, plate, filament_map, catalog)
            .into_bytes(),
        plate_maps: plate_maps(
            preserve_saved_plate_metadata,
            filament_map,
            &archive,
            plate_setting,
        ),
        filament_map: archive
            .sequence_map
            .unwrap_or(archive.resolved_filament_map),
        filament_sequence: archive.filament_sequence,
        gcode: processed.gcode,
        previews,
    };
    Ok((archive.project_settings, sliced))
}

pub fn export_sliced_3mf(
    input: &[u8],
    filename: &str,
    mut processed: ProcessedGCode,
    first_print_object_id: u32,
    (min_save, catalog, model_metadata): (bool, Option<&PresetCatalogHandle>, &[(String, String)]),
) -> Result<Vec<u8>, SliceError> {
    if filename.is_empty() || filename.contains(['/', '\\', '\0']) {
        return Err(invalid(
            "export requires a source filename without a directory",
        ));
    }
    let model = if let Some(archive) = processed.archive.as_mut()
        && let Some(mut model) = archive.stl_model.take()
    {
        if filename.to_ascii_lowercase().ends_with(".3mf") {
            for part in model
                .objects
                .iter_mut()
                .flat_map(|object| &mut object.parts)
            {
                part.source_file = filename.to_owned();
            }
        }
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
            model_metadata: model_metadata.to_vec(),
            plate_settings: Vec::new(),
            custom_gcodes: None,
        },
        SavedArchiveExtras::default(),
    )
}
