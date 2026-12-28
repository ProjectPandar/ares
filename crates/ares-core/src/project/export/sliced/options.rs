use crate::PresetCatalogHandle;
use crate::SliceError;
use crate::project::export::{EffectivePlate, MeshResources, saved_assets::ImageChanges};

pub(super) fn uses_selection(
    replacement: bool,
    selection: i32,
    plates: usize,
    repetitions: bool,
) -> bool {
    plates > 1 || repetitions || (selection != 1 && !replacement)
}

/// The loaded project with the volume transforms and the orientation of the slice.
pub(super) fn transformed_export_project(
    project: &crate::Project,
    context: &crate::SlicerContext<'_>,
    plate: Option<u32>,
) -> Result<Option<crate::Project>, SliceError> {
    let transforms = context.cli_saved_transforms();
    if transforms.is_empty() && !context.cli_orient {
        return Ok(None);
    }
    let mut project = project.copy_for_slice();
    project.apply_cli_saved_transforms(plate, transforms)?;
    if context.cli_orient {
        // The slice orients its own copy and reports it.
        crate::plater::apply_cli_orientation(&mut project, plate, None)?;
    }
    Ok(Some(project))
}

pub(super) struct PackageOptions<'a> {
    pub(super) min_save: bool,
    pub(super) full_saved_cli_slice: bool,
    // The loaded archive already carries sliced plate members and Native
    // re-emits the applied plate map for them (`bbs_3mf.cpp:8512-8515`);
    // unsliced inputs stay silent. See `plate_maps`.
    pub(super) preserve_saved_plate_metadata: bool,
    pub(super) catalog: Option<&'a PresetCatalogHandle>,
    pub(super) mesh_resources: Option<MeshResources>,
    pub(super) image_changes: ImageChanges,
    pub(super) stored_members: Vec<(String, Vec<u8>)>,
    pub(super) model_metadata: Vec<(String, String)>,
    pub(super) plate_settings: Vec<EffectivePlate>,
    pub(super) custom_gcodes: Option<Vec<u8>>,
    pub(super) plate_count: Option<usize>,
    pub(super) clear_unarranged_plate_instances: bool,
}
