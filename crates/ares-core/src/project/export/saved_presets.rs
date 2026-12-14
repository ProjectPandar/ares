use std::collections::BTreeMap;

use super::{
    MeshResources, SavedPlate, deferred, geometry, invalid, project_settings, write_package,
};
use crate::{
    ConfigOverrides, ConfigSubstitution, LoadSettingsRequest, NativeRefreshPresets,
    PresetCatalogHandle, SliceError, UpwardMachineSource,
    profiles::ProjectPresetRefresh,
    project::{ArchiveLimits, LoadedProfileProject, ProjectArchive},
};

/// Unsliced export input, with the first positional 3MF loaded before preset selection.
pub struct CliUnsliced3mf<'a> {
    input: &'a [u8],
    filename: &'a str,
    saved: Option<(ProjectArchive<'a>, Box<LoadedProfileProject>)>,
}

impl<'a> CliUnsliced3mf<'a> {
    pub fn admit(input: &'a [u8], filename: &'a str) -> Result<Self, SliceError> {
        if filename.is_empty() || filename.contains(['/', '\\', '\0']) {
            return Err(invalid(
                "export requires a source filename without a directory",
            ));
        }
        let mut saved = None;
        if filename.to_ascii_lowercase().ends_with(".3mf") {
            let mut archive = ProjectArchive::open(input, ArchiveLimits::PROJECT)?;
            if archive
                .paths()
                .any(|path| path.as_str() == "Metadata/model_settings.config")
            {
                let loaded = LoadedProfileProject::open_for_export(&mut archive)?;
                loaded.validate_post_process()?;
                saved = Some((archive, Box::new(loaded)));
            }
        }
        Ok(Self {
            input,
            filename,
            saved,
        })
    }

    pub fn substitutions(&self) -> &[ConfigSubstitution] {
        self.saved
            .as_ref()
            .map_or(&[], |(_, loaded)| loaded.substitutions())
    }

    pub fn uses_retained_filament_catalog(&self, presets: &LoadSettingsRequest<'_>) -> bool {
        presets.settings.is_empty()
            && presets.filaments.is_empty()
            && self
                .saved
                .as_ref()
                .is_some_and(|(_, loaded)| loaded.is_bbl_family_3mf())
    }

    pub fn upward_source(&self) -> Result<Option<&UpwardMachineSource>, SliceError> {
        match &self.saved {
            Some((_, loaded)) => loaded.upward_source(),
            None => Ok(None),
        }
    }

    pub fn export(self, presets: LoadSettingsRequest<'_>) -> Result<Vec<u8>, SliceError> {
        self.export_with_refresh(presets, None, None, (false, false))
    }

    pub fn export_with_refresh(
        self,
        presets: LoadSettingsRequest<'_>,
        refresh: Option<&NativeRefreshPresets>,
        catalog: Option<&PresetCatalogHandle>,
        refresh_options: (bool, bool),
    ) -> Result<Vec<u8>, SliceError> {
        self.export_with_refresh_and_overrides(
            (presets, &ConfigOverrides::default()),
            refresh,
            catalog,
            refresh_options,
        )
    }

    /// Apply explicit CLI config overrides after saved preset composition.
    pub fn export_with_refresh_and_overrides(
        self,
        (presets, overrides): (LoadSettingsRequest<'_>, &ConfigOverrides),
        refresh: Option<&NativeRefreshPresets>,
        catalog: Option<&PresetCatalogHandle>,
        (uptodate, skip_modified_gcodes): (bool, bool),
    ) -> Result<Vec<u8>, SliceError> {
        let catalog =
            catalog.filter(|_| refresh.is_none() && self.uses_retained_filament_catalog(&presets));
        if let Some((archive, loaded)) = self.saved {
            let retained = refresh.map(|presets| {
                ProjectPresetRefresh::native(presets, skip_modified_gcodes)
                    .with_cli_uptodate(uptodate)
            });
            let project = crate::profiles::project_for_3mf_export(
                (self.input, &presets, overrides),
                loaded,
                retained,
                catalog,
            )?;
            return export_saved(archive, self.filename, &project);
        }
        let object = geometry::load(self.input, self.filename)?;
        let settings = project_settings::write(&presets)?;
        write_package(
            &[object],
            settings,
            None,
            (
                &BTreeMap::new(),
                Vec::new(),
                None,
                (None, None),
                Vec::new(),
                None,
                None,
                None,
            ),
            None,
        )
    }
}

fn export_saved(
    archive: ProjectArchive<'_>,
    filename: &str,
    project: &crate::Project,
) -> Result<Vec<u8>, SliceError> {
    let raw = &project.documents().project_settings_raw;
    project.settings().validate_loaded_config(raw, true)?;
    let objects = project.objects();
    let refuse =
        || deferred("expected at least one saved plate and at least one ordinary part per object");
    if project.plates().is_empty()
        || objects.is_empty()
        || objects
            .iter()
            .any(|object| object.instances().is_empty() || object.volumes().is_empty())
    {
        return Err(refuse());
    }
    let (saved, extras) =
        geometry::from_saved_project_with_extras(archive, project, filename, false, true)?;
    if !extras.auxiliary.is_empty() {
        return Err(deferred("additional saved archive members"));
    }
    project_settings::require_single_nozzle(raw)?;
    let settings = project_settings::write_raw(raw, false)?;
    // Without a loaded ID the writer uses the instance's ObjectBase ID
    // (bbs_3mf.cpp:8596–8601): the allocated label the importer counter
    // assigns in build order (ObjectIdCounter::model_read starts at 4, each
    // object adds 3, Model.hpp:582–588; the first instance allocates 8).
    // Only the first entry per object per plate carries a loaded label
    // upstream (`obj_inst_map.emplace`, bbs_3mf.cpp:5002, applied at
    // :2498; the loader mirrors this), so later instances of one object
    // emit their allocated label here too, not the saved identify ID.
    let saved_plates = saved_plates(project).ok_or_else(refuse)?;
    let plate_maps = plate_maps(project);
    // Regenerated from the loaded entries, as on the scene route
    // (`bbs_3mf.cpp:9079-9126`): pause/template strings come from the
    // composed raw config.
    let custom_gcodes = crate::project::plate_custom_gcodes::save::write(
        project.plates_custom_gcodes(),
        &crate::project::plate_custom_gcodes::save::TickGCodes {
            pause: super::scene::text(raw, "machine_pause_gcode"),
            template: super::scene::text(raw, "template_custom_gcode"),
        },
    );
    write_package(
        &saved.objects,
        settings,
        None,
        (
            &project.documents().model_metadata,
            saved_plates,
            extras.previews,
            plate_maps,
            crate::project::layer_height_profiles::stored_members(project.objects())?,
            MeshResources::for_project(project, true),
            None,
            custom_gcodes,
        ),
        None,
    )
}

/// The plate's own filament maps as stored (bbs_3mf.cpp:8512-8534): emitted only
/// when the matching plate metadata keys are present.
fn plate_maps(project: &crate::Project) -> (Option<String>, Option<String>) {
    let metadata = &project.documents().model_settings.plates[0].metadata;
    let join = |values: Vec<i32>| {
        values
            .iter()
            .map(i32::to_string)
            .collect::<Vec<_>>()
            .join(" ")
    };
    let maps = metadata
        .iter()
        .rev()
        .find_map(|item| match item.key.as_str() {
            "filament_maps" | "filament_map" => {
                crate::project::plate_config::parse_plate_filament_map(&item.value)
            }
            _ => None,
        });
    let volumes = metadata
        .iter()
        .rev()
        .find_map(|item| match item.key.as_str() {
            "filament_volume_maps" => {
                crate::project::plate_config::parse_plate_volume_map(&item.value)
            }
            _ => None,
        });
    (maps.map(join), volumes.map(join))
}

/// Group the loaded instance records by their plate, in plate order,
/// paired with the plate's name, locked state and bed type as written by
/// the per-plate store (`PartPlate.cpp:8428-8441`, `bbs_3mf.cpp:8438-8449`).
/// Objects the plate records do not list are placed geometrically (see
/// `assign_unlisted`). A tuple naming an unknown or repeated instance is
/// refused.
fn saved_plates(project: &crate::Project) -> Option<Vec<SavedPlate>> {
    let objects = project.objects();
    let mut by_identity: BTreeMap<(u32, u32), (usize, usize)> = BTreeMap::new();
    for (index, object) in objects.iter().enumerate() {
        for (instance_index, instance) in object.instances().iter().enumerate() {
            if by_identity
                .insert(
                    (instance.object_id(), instance.instance_id()),
                    (index, instance_index),
                )
                .is_some()
            {
                return None;
            }
        }
    }
    let settings_plates = &project.documents().model_settings.plates;
    let mut seen: Vec<Vec<bool>> = objects
        .iter()
        .map(|object| vec![false; object.instances().len()])
        .collect();
    let mut plates = Vec::with_capacity(project.plates().len());
    for plate in project.plates() {
        let metadata = settings_plates.iter().find(|candidate| {
            candidate.metadata.iter().any(|item| {
                item.key == "plater_id" && item.value.trim().parse::<u32>() == Ok(plate.id())
            })
        });
        let mut instances = Vec::with_capacity(plate.instances().len());
        for [object_id, instance_id, _identify_id] in plate.instances() {
            let (index, instance_index) = *by_identity.get(&(*object_id, *instance_id))?;
            if seen[index][instance_index] {
                return None;
            }
            seen[index][instance_index] = true;
            let instance = &objects[index].instances()[instance_index];
            let id = instance
                .loaded_label_id()
                .filter(|&id| id > 0)
                .unwrap_or_else(|| instance.labeled_id());
            instances.push((index, *instance_id, id));
        }
        plates.push(SavedPlate {
            instances,
            bed_type: metadata.and_then(|plate| plate_bed_type(&plate.metadata)),
            name: metadata
                .and_then(|plate| {
                    plate
                        .metadata
                        .iter()
                        .rev()
                        .find(|item| item.key == "plater_name")
                        .map(|item| item.value.clone())
                })
                .unwrap_or_default(),
            locked: metadata
                .is_some_and(|plate| crate::project::plate_config::own_locked(&plate.metadata)),
        });
    }
    assign_unlisted(project, &mut plates, &seen);
    Some(plates)
}

/// Place objects no plate record lists as the CLI load places them:
/// `load_from_3mf_structure` creates the plates and rebuilds membership
/// geometrically (`PartPlate.cpp:8537-8690` at `:8690`,
/// `OrcaSlicer.cpp:4701`), assigning each instance to the first plate
/// whose build volume intersects its convex-hull box
/// (`reload_all_objects`, `PartPlate.cpp:7490-7544`;
/// `PartPlate::intersect_instance`, `:4619-4638`). An instance outside
/// every plate stays unassigned, as on the unprintable plate.
fn assign_unlisted(project: &crate::Project, plates: &mut [SavedPlate], seen: &[Vec<bool>]) {
    let settings = project.settings();
    let (width, depth) = super::super::plate_dimensions(settings);
    let cols = super::super::compute_colum_count(plates.len());
    let height = settings.printer.remaining.printable_height.0;
    for (index, object_seen) in seen.iter().enumerate() {
        let object = &project.objects()[index];
        for (instance_index, placed) in object_seen.iter().enumerate() {
            if *placed {
                continue;
            }
            let instance = &object.instances()[instance_index];
            let Some((min, max)) = instance_bbox(object, instance) else {
                continue;
            };
            let target = (0..plates.len()).find(|&plate_index| {
                let (x, y) = super::super::plate_origin_at(plate_index, cols, (width, depth));
                min[0] <= x + f64::from(width)
                    && max[0] >= x
                    && min[1] <= y + f64::from(depth)
                    && max[1] >= y
                    && min[2] <= height
                    && max[2] >= 0.0
            });
            if let Some(plate_index) = target {
                let id = instance
                    .loaded_label_id()
                    .filter(|&id| id > 0)
                    .unwrap_or_else(|| instance.labeled_id());
                plates[plate_index]
                    .instances
                    .push((index, instance.instance_id(), id));
            }
        }
    }
}

/// The instance's model-space box over its model-part volumes' vertices
/// (`ModelObject::instance_convex_hull_bounding_box` merges only
/// `is_model_part()` volumes, `Model.cpp:1803-1813`; the transformed
/// vertex box equals the transformed hull box).
fn instance_bbox(
    object: &crate::ProjectObject,
    instance: &crate::ProjectInstance,
) -> Option<([f64; 3], [f64; 3])> {
    let instance = instance.transform();
    let mut bounds: Option<([f64; 3], [f64; 3])> = None;
    for volume in object
        .volumes()
        .iter()
        .filter(|volume| volume.volume_type() == crate::ProjectVolumeType::ModelPart)
    {
        for vertex in volume.mesh().vertices() {
            let point = instance.transform_point(volume.transform().transform_point(*vertex));
            let point = [point.x, point.y, point.z];
            bounds = Some(match bounds {
                Some((min, max)) => (
                    [
                        min[0].min(point[0]),
                        min[1].min(point[1]),
                        min[2].min(point[2]),
                    ],
                    [
                        max[0].max(point[0]),
                        max[1].max(point[1]),
                        max[2].max(point[2]),
                    ],
                ),
                None => (point, point),
            });
        }
    }
    bounds
}

/// A present plate `bed_type` key is stored as `curr_bed_type` at import
/// (bbs_3mf.cpp:4643-4646, Cool Plate when unparseable) and written back
/// only where that option exists (:8446-8449).
fn plate_bed_type(metadata: &[crate::project::model_settings::Metadata]) -> Option<String> {
    metadata
        .iter()
        .rev()
        .find_map(|item| match item.key.as_str() {
            "bed_type" => Some(
                crate::project::plate_config::parse_bed_type(&item.value)
                    .unwrap_or(crate::ProjectBedType::CoolPlate)
                    .as_str()
                    .to_owned(),
            ),
            _ => None,
        })
}
