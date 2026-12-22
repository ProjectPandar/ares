//! Native `ModelObject::split` and `ModelVolume::split` model mutations.

use super::{
    Point3d, Project, ProjectInstance, ProjectMesh, ProjectObject, ProjectVolume,
    ProjectVolumeType, Transform3d,
};
use crate::{SliceError, options::OrcaInt};

mod components;
use components::{Component, split_mesh, whole_component};

impl Project {
    pub(crate) fn split_object(&mut self, object: usize) -> Result<Vec<ProjectObject>, SliceError> {
        let source = self
            .objects
            .get(object)
            .ok_or_else(|| SliceError::InvalidInput(format!("there is no object {object}")))?
            .clone();
        let model_parts = source
            .volumes
            .iter()
            .filter(|volume| volume.volume_type == ProjectVolumeType::ModelPart)
            .collect::<Vec<_>>();
        if model_parts.is_empty() {
            return Err(SliceError::InvalidInput(
                "split requires a model-part volume".to_owned(),
            ));
        }
        let source_metadata = self.object_metadata(object);
        let multi_volume = source.volumes.len() > 1;
        let mut next_object_id = self.next_object_id();
        let mut next_volume_id = self.next_volume_id();
        let mut results = Vec::new();
        let mut object_counter = 1;

        for volume in model_parts {
            let components = split_components(&volume.mesh, multi_volume)?;
            if components.is_empty() {
                continue;
            }
            let volume_overrides = volume.region_overrides.clone();
            let one_component = components.len() == 1;
            for component in components {
                let volume_id = next_volume_id;
                next_volume_id += 1;
                let object_id = next_object_id;
                next_object_id += 1;
                let name = split_object_name(one_component, volume, &source, object_counter);
                object_counter += 1;
                let (new_volume, shift) =
                    split_volume_geometry(volume, component, volume_id, false, false);
                let instances = shifted_instances(&source.instances, shift, object_id);
                let import_instances = instances.clone();
                let mut result = source.clone();
                result.id = object_id;
                result.name = name;
                result.volumes = vec![new_volume];
                result.instances = instances;
                result.import_instances = import_instances;
                result.cut_identity = None;
                result.config_edits.clear();
                apply_split_metadata(&mut result, &source_metadata, &volume_overrides)?;
                results.push(result);
            }
        }
        if results.len() < 2 {
            return Err(SliceError::InvalidInput(
                "the object does not contain multiple splittable components".to_owned(),
            ));
        }
        let old_id = source.id;
        self.objects.remove(object);
        self.objects.extend(results.iter().cloned());
        self.replace_model_object_id(old_id, results.iter().map(ProjectObject::id));
        self.replace_project_plate_instances(old_id, &results);
        Ok(results)
    }

    pub(crate) fn split_volume(&mut self, object: usize, volume: usize) -> Result<(), SliceError> {
        let source = self
            .objects
            .get(object)
            .ok_or_else(|| SliceError::InvalidInput(format!("there is no object {object}")))?;
        let source_volume = source.volumes.get(volume).ok_or_else(|| {
            SliceError::InvalidInput(format!("there is no volume {volume} of object {object}"))
        })?;
        if source_volume.volume_type != ProjectVolumeType::ModelPart {
            return Err(SliceError::InvalidInput(
                "split to parts requires a model-part volume".to_owned(),
            ));
        }
        let components = split_mesh(&source_volume.mesh)?;
        if components.len() < 2 {
            return Err(SliceError::InvalidInput(
                "the volume does not contain multiple splittable components".to_owned(),
            ));
        }
        let source_volume = source_volume.clone();
        // `ModelVolume::split` (`Model.cpp:3018`) sets every part's extruder
        // to the source volume's extruder id.
        let extruder = source_volume.effective_filament(source);
        let mut next_volume_id = self.next_volume_id();
        let volumes = components
            .into_iter()
            .enumerate()
            .map(|(index, component)| {
                let id = next_volume_id;
                next_volume_id += 1;
                let (mut volume, _) =
                    split_volume_geometry(&source_volume, component, id, true, true);
                volume.region_overrides.extruder = Some(OrcaInt(extruder));
                volume.name = format!("{}_{}", source_volume.name, index + 1);
                volume
            })
            .collect::<Vec<_>>();
        self.objects[object]
            .volumes
            .splice(volume..=volume, volumes);
        // `ModelVolume::split` (`Model.cpp:2965-3027`) resets each part's
        // source to the live volume frame; the imported instance frame
        // therefore follows the live instances after a split to parts.
        self.objects[object].import_instances = self.objects[object].instances.clone();
        Ok(())
    }

    fn next_object_id(&self) -> u32 {
        self.objects
            .iter()
            .map(ProjectObject::id)
            .max()
            .unwrap_or_default()
            .saturating_add(1)
    }

    fn next_volume_id(&self) -> u32 {
        self.objects
            .iter()
            .flat_map(ProjectObject::volumes)
            .map(ProjectVolume::id)
            .max()
            .unwrap_or_default()
            .saturating_add(1)
    }

    fn replace_model_object_id(&mut self, old_id: u32, new_ids: impl Iterator<Item = u32>) {
        let new_ids = new_ids.collect::<Vec<_>>();
        for model in &mut self.models {
            if let Some(index) = model.object_ids.iter().position(|id| *id == old_id) {
                model.object_ids.remove(index);
                model.object_ids.extend(new_ids.iter().copied());
            }
        }
    }

    fn replace_project_plate_instances(&mut self, old_id: u32, results: &[ProjectObject]) {
        for index in 0..self.plates.len() {
            let mut instances = Vec::new();
            let mut changed = false;
            for identity in self.plates[index].instances() {
                changed |= extend_split_identities(&mut instances, *identity, old_id, results);
            }
            if changed {
                self.replace_plate_instances(index, instances);
            }
        }
    }
}

fn split_components(mesh: &ProjectMesh, multi_volume: bool) -> Result<Vec<Component>, SliceError> {
    if !multi_volume {
        return split_mesh(mesh);
    }
    if mesh.triangles().len() < 3 {
        return Ok(Vec::new());
    }
    Ok(vec![whole_component(mesh)])
}

fn apply_split_metadata(
    result: &mut ProjectObject,
    source_metadata: &[crate::project::model_settings::Metadata],
    volume_overrides: &crate::RegionOptionOverrides,
) -> Result<(), SliceError> {
    for item in source_metadata {
        result
            .config_edits
            .insert(item.key.clone(), Some(item.value.clone()));
    }
    for (key, value) in volume_overrides.serialized_options()? {
        if result
            .region_overrides
            .deserialize_known_field(&key, &value)?
        {
            result.config_edits.insert(key, Some(value));
        }
    }
    Ok(())
}

fn extend_split_identities(
    instances: &mut Vec<[u32; 3]>,
    identity: [u32; 3],
    old_id: u32,
    results: &[ProjectObject],
) -> bool {
    if identity[0] != old_id {
        instances.push(identity);
        return false;
    }
    for instance in results.iter().filter_map(|object| {
        object
            .instances
            .iter()
            .find(|instance| instance.instance_id == identity[1])
    }) {
        instances.push([
            instance.object_id,
            instance.instance_id,
            instance.labeled_id(),
        ]);
    }
    true
}

fn split_object_name(
    one_component: bool,
    volume: &ProjectVolume,
    source: &ProjectObject,
    object_counter: usize,
) -> String {
    if one_component {
        return volume.name.clone();
    }
    format!("{}_{}", source.name, object_counter)
}

fn split_volume_geometry(
    source: &ProjectVolume,
    component: Component,
    id: u32,
    keep_offset: bool,
    keep_config: bool,
) -> (ProjectVolume, Point3d) {
    // `center_geometry_after_creation` (`Model.cpp:2793-2810`) adds the local bbox
    // centre to the copied volume offset, without the volume's linear part.
    let origin = source
        .transform
        .transform_point(Point3d::new(0.0, 0.0, 0.0));
    let shift = Point3d::new(
        origin.x + component.center.x,
        origin.y + component.center.y,
        origin.z + component.center.z,
    );
    let transform = if keep_offset {
        source.transform.without_translation().pretranslated(shift)
    } else {
        source.transform.without_translation()
    };
    let overrides = if keep_config {
        source.region_overrides.clone()
    } else {
        Default::default()
    };
    let volume = ProjectVolume::new(
        String::new(),
        id,
        component.mesh,
        transform,
        (
            source.name.clone(),
            source.volume_type,
            overrides,
            Transform3d::IDENTITY,
        ),
    );
    (volume, shift)
}

impl ProjectVolume {
    /// `ModelVolume::is_splittable` (Model.cpp:2703-2710): the mesh holds a
    /// second disconnected patch (`its_is_splittable`, MeshSplitImpl.hpp:203).
    pub fn is_splittable(&self) -> bool {
        crate::mesh_slicer::has_second_patch(self.mesh().triangles())
    }
}

fn shifted_instances(
    instances: &[ProjectInstance],
    shift: Point3d,
    object_id: u32,
) -> Vec<ProjectInstance> {
    instances
        .iter()
        .cloned()
        .map(|mut instance| {
            instance.object_id = object_id;
            instance.transform = instance.transform.translated(shift);
            instance
        })
        .collect()
}
