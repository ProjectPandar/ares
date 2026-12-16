use super::super::{
    SavedPlate,
    package::{plate_options, plate_record},
};
use crate::project::{compute_colum_count, plate_bounds, plate_origin_at};

/// The plate's own filament maps as stored (bbs_3mf.cpp:8512-8534): emitted only
/// when the matching plate metadata keys are present.
pub(in crate::project::export) fn plate_maps(
    metadata: &[crate::project::model_settings::Metadata],
) -> super::super::PlateMaps {
    use super::super::map_values;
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
    (maps, volumes.as_deref().map(map_values))
}

/// The plate records as written by the per-plate store
/// (`PartPlate.cpp:8428-8441`, `bbs_3mf.cpp:8438-8449`): plate order,
/// paired with each plate's name, locked state and bed type.
/// Membership itself is rebuilt geometrically for every instance
/// (see `assign_geometric`), as the CLI load rebuilds it; the records
/// only supply the plates.
pub(super) fn saved_plates(project: &crate::Project) -> Option<Vec<SavedPlate>> {
    let settings_plates = &project.documents().model_settings.plates;
    let mut plates = Vec::with_capacity(project.plates().len());
    for plate in project.plates() {
        let metadata = plate_record(settings_plates, plate.id());
        plates.push(SavedPlate {
            instances: Vec::new(),
            bed_type: metadata.and_then(|plate| plate_bed_type(&plate.metadata)),
            maps: metadata
                .map(|p| plate_maps(&p.metadata))
                .unwrap_or_default(),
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
            options: metadata
                .map(|p| plate_options(&p.metadata))
                .unwrap_or_default(),
            map_mode: crate::project::plate_config::own_map_mode(
                metadata.map_or(&[], |plate| plate.metadata.as_slice()),
            ),
        });
    }
    assign_geometric(project, &mut plates);
    Some(plates)
}

// PartPlate.cpp:8450-8454 stores the geometrically assigned pairs. The
// single-plate sliced writer supports only fully contained instances.
pub(crate) fn sliced_plate_instances(
    project: &crate::Project,
) -> Result<Vec<(usize, u32, u32)>, crate::SliceError> {
    let mut plate = SavedPlate::plain(Vec::new());
    assign_geometric(project, std::slice::from_mut(&mut plate));
    let mut instances = project
        .objects()
        .iter()
        .flat_map(|object| object.instances());
    if instances.clone().count() != plate.instances.len()
        || instances.any(|instance| !instance.is_inside_print_volume())
    {
        return Err(super::super::deferred(
            "sliced export requires all saved instances fully inside the plate",
        ));
    }
    Ok(plate.instances)
}

/// Assign every instance to a plate as the CLI load places them:
/// `load_from_3mf_structure` creates the plates and rebuilds membership
/// geometrically (`PartPlate.cpp:8537-8690` at `:8690`,
/// `OrcaSlicer.cpp:4701`), assigning each instance to the first plate
/// whose build volume intersects its convex-hull box
/// (`reload_all_objects`, `PartPlate.cpp:7490-7544`;
/// `PartPlate::intersect_instance`, `:4619-4638`). Instances are
/// visited in model order, so each plate's list is in the sorted
/// (object, instance) order upstream's set iterates. An instance
/// outside every plate stays unassigned, as on the unprintable plate.
pub(in crate::project::export) fn assign_geometric(
    project: &crate::Project,
    plates: &mut [SavedPlate],
) {
    let settings = project.settings();
    let shape = plate_bounds::shape(settings);
    let size = plate_bounds::dimensions(shape);
    let cols = compute_colum_count(plates.len());
    let height = settings.printer.remaining.printable_height.0 as i32;
    for (index, object) in project.objects().iter().enumerate() {
        for instance in object.instances() {
            let Some(bbox) = instance_bbox(object, instance) else {
                continue;
            };
            let target = (0..plates.len()).find(|&plate_index| {
                let (x, y) = plate_origin_at(plate_index, cols, size);
                let volume = plate_bounds::build_volume(shape, [x, y], height);
                plate_bounds::intersects(volume, &bbox)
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
) -> Option<plate_bounds::BoundingBox> {
    let instance = instance.transform();
    let mut bounds: Option<plate_bounds::BoundingBox> = None;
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
