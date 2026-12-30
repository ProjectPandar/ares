use super::super::saved_assets::SavedArchiveExtras;
use super::super::{
    DEFAULT_SLICED_FILAMENT_MAP, EffectivePlate, SlicedMembers, deferred, geometry, invalid, xml,
};
use super::plate_maps::plate_maps;
use super::{PackageOptions, write_sliced_3mf_package};
use crate::{PresetCatalogHandle, ProcessedGCode, SliceError, WindowSliceSnapshot};

pub(super) fn apply_archive_transforms(
    model: &mut crate::project::export::SavedModel,
    archive: Option<&crate::SlicedArchive>,
) {
    let Some(archive) = archive else {
        return;
    };
    for instance in &archive.plate_instances {
        if let Some(target) = model
            .objects
            .get_mut(instance.model_index)
            .and_then(|object| object.instances.get_mut(instance.instance_index as usize))
        {
            target.transform = instance.transform;
        }
    }
}

pub(in crate::project::export) fn sliced_member(
    processed: ProcessedGCode,
    archive: crate::SlicedArchive,
    (plate, first_print_object_id): (u32, u32),
    (full_saved_cli_slice, preserve_saved_plate_metadata, catalog, plate_setting): (
        bool,
        bool,
        Option<&PresetCatalogHandle>,
        Option<&EffectivePlate>,
    ),
) -> (Vec<u8>, SlicedMembers) {
    let filament_map = if full_saved_cli_slice {
        archive
            .saved_single_nozzle_filament_map
            .as_deref()
            .unwrap_or(DEFAULT_SLICED_FILAMENT_MAP)
    } else {
        DEFAULT_SLICED_FILAMENT_MAP
    };
    let plate_maps = plate_maps(
        preserve_saved_plate_metadata,
        filament_map,
        &archive,
        plate_setting,
    );
    let sliced = SlicedMembers {
        plate,
        object_ids: archive
            .plate_instances
            .iter()
            .map(|instance| {
                (
                    instance.model_index,
                    instance.instance_index,
                    instance.identify_id,
                )
            })
            .collect(),
        plate_json: xml::plate_json(&archive, first_print_object_id, plate_setting),
        slice_info: xml::slice_info(
            &archive,
            &processed,
            plate,
            plate_maps.0.as_deref(),
            catalog,
        )
        .into_bytes(),
        plate_maps,
        filament_map: archive
            .sequence_map
            .unwrap_or(archive.resolved_filament_map),
        filament_sequence: archive.filament_sequence,
        enable_filament_dynamic_map: archive.enable_filament_dynamic_map,
        gcode: processed.gcode,
        statistics: archive.statistics,
    };
    (archive.project_settings, sliced)
}

pub(in crate::project::export) fn sliced_member_snapshot(
    snapshot: &WindowSliceSnapshot,
    (plate, first_print_object_id): (u32, u32),
    plate_setting: Option<&EffectivePlate>,
    gcode: Vec<u8>,
) -> SlicedMembers {
    let archive = &snapshot.archive;
    let plate_maps = plate_maps(false, DEFAULT_SLICED_FILAMENT_MAP, archive, plate_setting);
    SlicedMembers {
        plate,
        object_ids: archive
            .plate_instances
            .iter()
            .map(|instance| {
                (
                    instance.model_index,
                    instance.instance_index,
                    instance.identify_id,
                )
            })
            .collect(),
        plate_json: xml::plate_json(archive, first_print_object_id, plate_setting),
        slice_info: xml::slice_info_snapshot(
            archive,
            snapshot,
            plate,
            plate_maps.0.as_deref(),
            None,
        )
        .into_bytes(),
        plate_maps,
        filament_map: archive
            .sequence_map
            .clone()
            .unwrap_or_else(|| archive.resolved_filament_map.clone()),
        filament_sequence: archive.filament_sequence.clone(),
        enable_filament_dynamic_map: archive.enable_filament_dynamic_map,
        gcode,
        statistics: archive.statistics.clone(),
    }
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
    let custom_gcodes = processed.archive.as_ref().and_then(|archive| {
        let (plates, pause, template) = &archive.custom_gcodes;
        super::custom_gcodes::write_for_archive(
            plates,
            (pause, template),
            Some(archive.project_settings.as_slice()),
        )
    });
    let mesh_resources = super::super::MeshResources::for_clones(&model.objects);
    write_sliced_3mf_package(
        model,
        processed,
        first_print_object_id,
        PackageOptions {
            min_save,
            full_saved_cli_slice: false,
            preserve_saved_plate_metadata: false,
            catalog,
            mesh_resources,
            image_changes: Default::default(),
            stored_members: Vec::new(),
            model_metadata: model_metadata.to_vec(),
            plate_settings: Vec::new(),
            custom_gcodes,
            plate_count: None,
            clear_unarranged_plate_instances: false,
        },
        SavedArchiveExtras::default(),
    )
}
