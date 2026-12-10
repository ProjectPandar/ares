use crate::Project;

pub(super) fn saved_print_object_id(project: &Project) -> Result<u32, &'static str> {
    if project.plates().len() != 1 {
        return Err("sliced export requires one saved plate");
    }
    let volumes = validate_saved_objects(project)?;
    Ok(print_object_id(
        project.objects().len() as u32,
        volumes,
        true,
    ))
}

pub(super) fn validate_saved_objects(project: &Project) -> Result<u32, &'static str> {
    let mut volumes = 0;
    for object in project.objects() {
        let [instance] = object.instances() else {
            return Err("sliced export requires one saved instance per object");
        };
        if !instance.printable()
            || object
                .volumes()
                .iter()
                .any(|volume| volume.volume_type() != crate::ProjectVolumeType::ModelPart)
        {
            return Err("sliced export requires printable instances of ordinary model parts");
        }
        volumes += object.volumes().len() as u32;
    }

    Ok(volumes)
}

/// The CLI's first `PrintObject` ID after loading `objects` model objects with `volumes` volumes.
pub fn print_object_id(objects: u32, volumes: u32, saved: bool) -> u32 {
    print_object_id_for_plates(objects, volumes, u32::from(saved))
}

pub(super) fn print_object_id_for_plates(objects: u32, volumes: u32, saved_plates: u32) -> u32 {
    // The direct STL path uses one fresh model object and one volume. The saved
    // path starts with the same ObjectBase allocation sequence.
    let model = 2; // Model + ModelWipeTower (Model.hpp:1704,1753).
    let config = 1; // ModelConfigObject (Model.hpp:86–104).
    let object = 1 + config + 1; // ModelObject + config + LayerHeightProfile (582–588).
    let instance = 1; // ModelInstance (1562–1567).
    let volume = 1 + config + 4 + 8; // ModelVolume, config and FacetsAnnotations (904–935).
    let input = 2 * model + (object + instance) * objects + volume * volumes;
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
