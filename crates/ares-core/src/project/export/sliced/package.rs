use super::super::saved_assets::{ImageChanges, PlateImages, SavedArchiveExtras};
use super::super::{EffectivePlate, SavedModel, Sliced, invalid, write_package};
use super::member::sliced_member;
use super::object_ids;
use super::options::PackageOptions;
use super::records;
use crate::project::CliPlatePlacement;
use crate::{ProcessedGCode, SliceError};

pub(super) fn write_sliced_3mf_package(
    mut model: SavedModel,
    mut processed: ProcessedGCode,
    first_print_object_id: u32,
    PackageOptions {
        min_save,
        full_saved_cli_slice,
        preserve_saved_plate_metadata,
        catalog,
        mesh_resources,
        image_changes,
        stored_members,
        model_metadata,
        plate_settings,
        custom_gcodes,
        plate_count,
        clear_unarranged_plate_instances,
    }: PackageOptions<'_>,
    extras: SavedArchiveExtras,
) -> Result<Vec<u8>, SliceError> {
    let mut archive = processed
        .archive
        .take()
        .ok_or_else(|| invalid("sliced export requires captured plate data"))?;
    let project_presets = archive.project_presets.clone();
    let loaded_metadata = &model.metadata;
    records::check_instances(&archive, &model, full_saved_cli_slice)?;
    let placement = if image_changes.arranged {
        CliPlatePlacement::Arranged
    } else if full_saved_cli_slice {
        archive.cli_plate_placement
    } else {
        CliPlatePlacement::Unchanged
    };
    if placement != CliPlatePlacement::Unchanged {
        // OrcaSlicer.cpp:4681–4697,8081 exports the placed model, including
        // plate members without a printable copy (PrintApply.cpp:193–225).
        for member in &archive.plate_instances {
            let instance = model.objects[member.model_index]
                .instances
                .get_mut(member.instance_index as usize)
                .ok_or_else(|| invalid("captured plate does not match model objects"))?;
            instance.transform = member.transform;
        }
    }
    let arranged = placement == CliPlatePlacement::Arranged;
    if clear_unarranged_plate_instances && !arranged {
        archive.plate_instances.clear();
    }
    let previews = PlateImages::keep(
        extras.previews,
        1,
        ImageChanges {
            arranged,
            ..image_changes
        },
    );
    let (settings, sliced) = sliced_member(
        processed,
        archive,
        (
            1,
            first_print_object_id + object_ids::arranged_plate_object_offset(arranged),
        ),
        (
            full_saved_cli_slice,
            preserve_saved_plate_metadata,
            catalog,
            EffectivePlate::find(&plate_settings, 1),
        ),
    );
    write_package(
        &model.objects,
        (settings, &[]),
        Some(Sliced {
            members: vec![sliced],
            plate_count,
            custom_gcodes,
            cover_targets: [
                model
                    .thumbnails
                    .iter()
                    .find(|thumbnail| thumbnail.key == "Thumbnail_Middle")
                    .map(|thumbnail| thumbnail.value.clone()),
                model
                    .thumbnails
                    .iter()
                    .find(|thumbnail| thumbnail.key == "Thumbnail_Small")
                    .map(|thumbnail| thumbnail.value.clone()),
            ],
            model_metadata,
            skip_model: min_save,
            mesh_resources,
            plate_settings,
        }),
        (
            loaded_metadata,
            Vec::new(),
            Some(previews),
            &extras.auxiliary,
            stored_members,
            None,
            None,
            None,
            project_presets,
            model.cut_information,
        ),
        (
            None,
            false,
            true,
            crate::project::export::ProjectExportMode::Project,
        ),
    )
}
