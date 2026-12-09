use super::{Project, ProjectInstance, stl_object};
use crate::project::domain::{ImportedStl, object_id::ObjectIdCounter};

impl Project {
    pub(crate) fn from_cli_stl_models(mut models: Vec<ImportedStl>) -> Self {
        if models.len() == 1 && models[0].cli_clone_count == 1 {
            return Self::from_imported_stl(
                models.pop().unwrap(),
                Default::default(),
                Default::default(),
            );
        }
        let filename = models[0].volume().name.clone();
        let model_count = models.len();
        let object_count: usize = models.iter().map(|m| usize::from(m.cli_clone_count)).sum();
        // OrcaSlicer.cpp:1940–1967 clones within each input model before the
        // merge at :4040–4055. A single input model keeps its loaded instance IDs.
        let (mut labels, mut original_label) = if model_count == 1 {
            let (labels, first) = ObjectIdCounter::cli_stl_read();
            (labels, Some(first))
        } else {
            (
                ObjectIdCounter::cli_stl_merge(
                    model_count as u32,
                    (object_count - model_count) as u32,
                ),
                None,
            )
        };
        let mut objects = Vec::with_capacity(object_count);
        let mut instances = Vec::with_capacity(object_count);
        let expanded = models.into_iter().flat_map(|imported| {
            let transform = imported.ground_transform();
            let count = usize::from(imported.cli_clone_count);
            let slot = imported.cli_filament_slot;
            std::iter::repeat_n(imported.volume, count)
                .enumerate()
                .map(move |(copy, volume)| {
                    (volume, (count > 1).then_some(copy + 1), transform, slot)
                })
        });
        for (index, (mut volume, suffix, transform, slot)) in expanded.enumerate() {
            let index = index as u32;
            let name = volume.name.clone();
            volume.id = index;
            volume.mesh_preparation.key = index as i32;
            let mut object = stl_object(&name, index, volume);
            object.region_overrides.extruder = slot;
            if let Some(suffix) = suffix {
                object.name = format!("{name}_{suffix}");
            }
            let label = original_label
                .take()
                .unwrap_or_else(|| labels.clone_stl_instance());
            let identity = [object.id, 0, label];
            object
                .instances
                .push(ProjectInstance::new(identity, true, true, transform));
            objects.push(object);
            instances.push(identity);
        }
        let mut project = Self::from_stl_objects(&filename, objects);
        project.initialize_plate(instances);
        project
    }
}
