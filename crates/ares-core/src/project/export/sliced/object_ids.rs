use crate::{CliArrangeMode, Project};

/// `OrcaSlicer.cpp:5619-5627`: the arrange branch default-constructs
/// `Model original_model`, allocating Model and ModelWipeTower ObjectBase IDs.
pub(super) fn arrange_object_id_offset(is_bbl: bool, arrange: CliArrangeMode) -> u32 {
    let need_arrange = match arrange {
        CliArrangeMode::Disable => false,
        CliArrangeMode::Force => true,
        CliArrangeMode::Auto => !is_bbl,
    };
    if need_arrange { 2 } else { 0 }
}

pub(super) fn saved_print_object_id(
    project: &Project,
    plate_members: bool,
) -> Result<u32, &'static str> {
    let (volumes, instances) = validate_saved_objects(project, plate_members)?;
    let split_extra: u32 = project
        .objects()
        .iter()
        .map(crate::project::ProjectObject::split_allocation_extra)
        .sum();
    Ok(print_object_id_for_plates(
        project.objects().len() as u32,
        volumes,
        instances + split_extra,
        project.plates().len() as u32,
    ))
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
pub fn print_object_id(
    objects: u32,
    volumes: u32,
    saved: bool,
    arrange_original_model: bool,
) -> u32 {
    // Direct paths carry one instance per object. The count includes the
    // `Model original_model` default-constructed at OrcaSlicer.cpp:5619-5621
    // in the `else if (need_arrange)` branch; when arrange does not run, its
    // Model and ModelWipeTower members (two ObjectBase IDs, Model.hpp:1704,1753)
    // are not allocated, independent of object or instance count.
    print_object_id_for_plates(objects, volumes, objects, u32::from(saved))
        - if arrange_original_model { 0 } else { 2 }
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
    let plate_preparation = if saved_plates == 0 {
        2 // Two more model allocations are avoided when no saved plate is restored.
    } else {
        saved_plates * (1 + print) // Replacement PartPlate + Print (PartPlate.cpp:6589–6605).
    };
    let slice_copy = model; // Default construct before copying IDs (OrcaSlicer.cpp:6466–6470).
    let print_object = 1; // Print::apply (PrintApply.cpp:1977).
    input + model_moves + initial_list + plate_preparation + slice_copy + print_object
}

// `OrcaSlicer.cpp:5619-5627`: the arrange branch default-constructs
// `Model original_model`, allocating Model and ModelWipeTower ObjectBase IDs.
pub(super) fn arranged_plate_object_offset(arranged: bool) -> u32 {
    if arranged { 2 } else { 0 }
}
