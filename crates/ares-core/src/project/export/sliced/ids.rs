//! Print-object ID allocation for sliced export (`Model.hpp` object bases).

use crate::Project;

// OrcaSlicer.cpp:5627–5634 constructs `Model original_model` only in the forced arrange branch.
// Model.hpp:1752–1753 and :1605–1608 allocate its Model and ModelWipeTower IDs.
// Model.cpp:109–127,1267–1306 and Model.hpp:1253–1263,1548–1549 preserve copied IDs,
// so object, volume, and instance counts do not increase this allocation count.
pub(super) fn forced_arrangement_original_model_ids(force_arrange: bool) -> u32 {
    if !force_arrange {
        return 0;
    }
    const MODEL_ID: u32 = 1;
    const WIPE_TOWER_ID: u32 = 1;
    MODEL_ID + WIPE_TOWER_ID
}

pub(super) fn saved_print_object_id(project: &Project) -> Result<u32, &'static str> {
    if project.plates().len() != 1 {
        return Err("sliced export requires one saved plate");
    }
    let objects = project.objects();
    let mut volumes = 0;
    let mut instances = 0;
    for object in objects {
        if object.instances().is_empty() {
            return Err("sliced export requires one saved instance per object");
        }
        if object
            .instances()
            .iter()
            .any(|instance| !instance.printable())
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

    Ok(print_object_id(
        objects.len() as u32,
        volumes,
        instances,
        true,
    ))
}

/// The CLI's first `PrintObject` ID after loading `objects` model objects with `volumes` volumes.
pub fn print_object_id(objects: u32, volumes: u32, instances: u32, saved: bool) -> u32 {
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
    let plate_preparation = if saved {
        1 + print // Replacement plate + Print (PartPlate.cpp:6589–6605).
    } else {
        2 // Two more model allocations are avoided when no saved plate is restored.
    };
    let slice_copy = model; // Default construct before copying IDs (OrcaSlicer.cpp:6466–6470).
    let print_object = 1; // Print::apply (PrintApply.cpp:1977).
    input + model_moves + initial_list + plate_preparation + slice_copy + print_object
}
