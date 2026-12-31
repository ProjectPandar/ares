use crate::{CliArrangeMode, Project};

/// `OrcaSlicer.cpp:1978,5051-5066`: whether the run arranges every loaded project.
pub(super) fn arranges(is_bbl: bool, arrange: CliArrangeMode) -> bool {
    match arrange {
        CliArrangeMode::Disable => false,
        CliArrangeMode::Force => true,
        CliArrangeMode::Auto => !is_bbl,
    }
}

pub(super) fn saved_print_object_id(
    project: &Project,
    plate_members: bool,
) -> Result<u32, &'static str> {
    let (volumes, instances) = validate_saved_objects(project, plate_members)?;
    let split_extra: u32 = project
        .objects()
        .iter()
        .filter_map(|object| object.split_allocation)
        .sum();
    Ok(print_object_id_for_plates(
        project.objects().len() as u32,
        volumes,
        instances + split_extra,
        project.plates().len() as u32,
    ) + project.cli_repair_id_offset)
}

pub(super) fn validate_saved_objects(
    project: &Project,
    plate_members: bool,
) -> Result<(u32, u32), &'static str> {
    let mut volumes = 0u32;
    let mut instances = 0u32;
    for object in project.objects() {
        if object.instances().is_empty() {
            return Err("sliced export requires one saved instance per object");
        }
        if (!plate_members
            && object
                .instances()
                .iter()
                .any(|instance| !instance.printable()))
            || object.volumes().iter().any(|volume| {
                !matches!(
                    volume.volume_type(),
                    crate::ProjectVolumeType::ModelPart
                        | crate::ProjectVolumeType::ParameterModifier
                        | crate::ProjectVolumeType::NegativeVolume
                        | crate::ProjectVolumeType::SupportEnforcer
                        | crate::ProjectVolumeType::SupportBlocker
                )
            })
        {
            return Err("sliced export requires printable instances of ordinary model parts");
        }
        volumes += object.volumes().len() as u32;
        instances += object.instances().len() as u32;
    }
    Ok((volumes, instances))
}

/// The CLI's first `PrintObject` ID after loading `objects` model objects with `volumes` volumes.
pub fn print_object_id(objects: u32, volumes: u32, arranged: bool) -> u32 {
    // Direct paths carry one instance per object and no saved plate.
    print_object_id_for_plates(objects, volumes, objects, 0)
        + arranged_plate_object_offset(arranged)
}

/// First `PrintObject` ID for a loaded geometry project, including split copies.
pub fn print_object_id_for_project(project: &Project, arranged: bool) -> u32 {
    let objects = project.objects();
    let volumes = objects
        .iter()
        .map(|object| object.volumes().len() as u32)
        .sum();
    let instances = objects
        .iter()
        .map(|object| object.instances().len() as u32 + object.split_allocation.unwrap_or(0))
        .sum();
    print_object_id_for_plates(objects.len() as u32, volumes, instances, 0)
        + arranged_plate_object_offset(arranged)
}

pub(super) fn print_object_id_for_plates(
    objects: u32,
    volumes: u32,
    instances: u32,
    saved_plates: u32,
) -> u32 {
    // The direct STL path uses one fresh model object and one volume. The saved
    // path starts with the same ObjectBase allocation sequence.
    let model = 2; // Model + ModelWipeTower (Model.hpp:1704,1753).
    let config = 1; // ModelConfigObject (Model.hpp:86–104).
    let object = 1 + config + 1; // ModelObject + config + LayerHeightProfile (582–588).
    let instance = 1; // ModelInstance (1562–1567).
    let volume = 1 + config + 4 + 8; // ModelVolume, config and FacetsAnnotations (904–935).
    let input = 2 * model + object * objects + instance * instances + volume * volumes;
    // The reader's return and the CLI vector insertion each construct a tower
    // but preserve the existing model ID (Model.cpp:489–516; OrcaSlicer.cpp:2008).
    let model_moves = 2;
    let print = 1 + model; // PrintBase and its private model (PrintBase.hpp:390,561).
    let initial_list = 3 + print; // PartPlateList and two PartPlates (PartPlate.cpp:5966–5995).
    let plate_preparation = saved_plates * (1 + print); // Replacement PartPlate + Print (PartPlate.cpp:6589–6605).
    let slice_copy = model; // Default construct before copying IDs (OrcaSlicer.cpp:6466–6470).
    let print_object = 1; // Print::apply (PrintApply.cpp:1977).
    input + model_moves + initial_list + plate_preparation + slice_copy + print_object
}

// `OrcaSlicer.cpp:5619-5627`: the arrange branch default-constructs
// `Model original_model`, allocating Model and ModelWipeTower ObjectBase IDs.
pub(in crate::project::export) fn arranged_plate_object_offset(arranged: bool) -> u32 {
    if arranged { 2 } else { 0 }
}

/// `PartPlateList::load_from_3mf_structure` recreates every saved plate and its
/// `Print` (`PartPlate.cpp:8537-8605,6577-6605`), allocating 1 + (1 + 2) IDs per plate.
pub(in crate::project::export) fn reloaded_plate_object_offset(saved_plates: u32) -> u32 {
    saved_plates * 4
}
