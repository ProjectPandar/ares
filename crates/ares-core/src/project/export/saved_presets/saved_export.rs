use super::plates;
use crate::{
    ConfigOverrides, SliceError,
    options::flush_matrix::PreparationContext,
    project::{
        ProjectArchive,
        export::{
            MeshResources, SavedPlate, deferred, geometry, project_settings,
            saved_assets::{ImageChanges, PlateImages},
            scene, write_package,
        },
    },
};

pub(super) struct SavedExportContext<'a> {
    pub(super) mesh_metadata: &'a [(String, String)],
    pub(super) overrides: &'a ConfigOverrides,
    pub(super) image_changes: ImageChanges,
    pub(super) min_save: bool,
    pub(super) loaded_filament_count: usize,
}

pub(super) fn export_saved(
    (archive, filename): (ProjectArchive<'_>, &str),
    (project, saved_plates): (&crate::Project, Option<Vec<SavedPlate>>),
    preparation: &PreparationContext,
    context: SavedExportContext<'_>,
) -> Result<Vec<u8>, SliceError> {
    let raw = &project.documents().project_settings_raw;
    project.settings().validate_loaded_config(raw, true)?;
    let objects = project.objects();
    let refuse =
        || deferred("expected at least one saved plate and at least one ordinary part per object");
    if objects.is_empty() {
        return Err(refuse());
    }
    let (saved, extras) =
        geometry::from_saved_project_with_extras(archive, project, filename, false, true)?;
    let previews = PlateImages::keep(
        extras.previews,
        project.plates().len(),
        context.image_changes,
    );
    let auxiliary = extras.auxiliary;
    let raw = project_settings::saved_settings(
        project,
        preparation,
        context.overrides,
        context.loaded_filament_count,
    )?;
    let settings = project_settings::write_raw(&raw)?;
    // Without a loaded ID the writer uses the instance's ObjectBase ID
    // (bbs_3mf.cpp:8596–8601): the allocated label the importer counter
    // assigns in build order (ObjectIdCounter::model_read starts at 4, each
    // object adds 3, Model.hpp:582–588; the first instance allocates 8).
    // Only the first entry per object per plate carries a loaded label
    // upstream (`obj_inst_map.emplace`, bbs_3mf.cpp:5002, applied at
    // :2499; the loader mirrors this), so later instances of one object
    // emit their allocated label here too, not the saved identify ID.
    let saved_plates = match saved_plates {
        Some(saved_plates) => saved_plates,
        None => plates::saved_plates(project).ok_or_else(refuse)?,
    };
    // Regenerated from the loaded entries, as on the scene route
    // (`bbs_3mf.cpp:9079-9126`): pause/template strings come from the
    // composed raw config.
    let custom_gcodes = crate::project::plate_custom_gcodes::save::write(
        project.plates_custom_gcodes(),
        &crate::project::plate_custom_gcodes::save::TickGCodes {
            pause: scene::text(&raw, "machine_pause_gcode"),
            template: scene::text(&raw, "template_custom_gcode"),
        },
    );
    let stored_members = crate::project::layer_height_profiles::stored_members(project.objects())?;
    write_package(
        &saved.objects,
        (settings, context.mesh_metadata),
        None,
        (
            &project.documents().model_metadata,
            saved_plates,
            Some(previews),
            &auxiliary,
            stored_members,
            MeshResources::for_project(project, true),
            None,
            custom_gcodes,
            project.documents().project_presets.clone(),
            saved.cut_information,
        ),
        (
            None,
            context.min_save,
            true,
            crate::project::export::ProjectExportMode::Project,
        ),
    )
}
