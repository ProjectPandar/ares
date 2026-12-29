//! Native `ModelObject::split` and `ModelVolume::split` model mutations.

use super::{
    Point3d, Project, ProjectInstance, ProjectMesh, ProjectObject, ProjectVolume,
    ProjectVolumeType, Transform3d, painting::restore_painting,
};
use crate::{SliceError, options::OrcaInt};

mod components;
mod preview;
use components::{Component, split_mesh, whole_component};
pub(crate) use preview::SplitPreview;

impl Project {
    /// `Plater::priv::split_object` answer handling (`Plater.cpp:10382-10391`):
    /// `keep_z` is Yes (`split_auto_drop=false`), which disables Auto Drop on
    /// every result and lifts only below-bed results; No/`true` follows
    /// `load_model_objects`'s `ensure_on_bed(false)`, grounding every result by
    /// instance 0's model-part min Z (`split_object` sets `auto_drop = true` on
    /// every result, matching `Model::add_object()`'s default).
    pub(crate) fn settle_split_objects(&mut self, first: usize, keep_z: bool) {
        for object in &mut self.objects[first..] {
            settle_split_result(object, keep_z);
        }
    }

    pub(crate) fn split_object(
        &mut self,
        object: usize,
        preview: Option<&SplitPreview>,
        keep_painting: bool,
    ) -> Result<Vec<ProjectObject>, SliceError> {
        let source = self
            .objects
            .get(object)
            .ok_or_else(|| SliceError::InvalidInput(format!("there is no object {object}")))?
            .clone();
        if !source
            .volumes
            .iter()
            .any(|volume| volume.volume_type == ProjectVolumeType::ModelPart)
        {
            return Err(SliceError::InvalidInput(
                "split requires a model-part volume".to_owned(),
            ));
        }
        let source_metadata = self.object_metadata(object);
        let multi_volume = source.volumes.len() > 1;
        let preview = preview.filter(|preview| preview.matches(&source));
        let mut results = Vec::new();
        let mut object_counter = 1;

        for (volume_index, volume) in source.volumes.iter().enumerate() {
            if volume.volume_type != ProjectVolumeType::ModelPart {
                continue;
            }
            // Multi-part COPY_FACETS uses the painting at split time, not the preview's.
            let preview_components = if multi_volume {
                None
            } else {
                preview.and_then(|preview| preview.components.get(volume_index))
            };
            let mut components = if let Some(components) = preview_components {
                components.clone()
            } else {
                object_split_components(&volume.mesh, multi_volume)?
            };
            if components.is_empty() {
                continue;
            }
            let saved_painting = (!multi_volume && keep_painting)
                .then(|| volume.save_painting())
                .flatten();
            let volume_overrides = volume.region_overrides.clone();
            let one_component = components.len() == 1;
            for component in &mut components {
                if !multi_volume {
                    restore_painting(
                        &mut component.mesh,
                        saved_painting.as_ref(),
                        component.center,
                        None,
                    )?;
                }
                let component = component.clone();
                let volume_id = self.allocate_volume_ids(1);
                let object_id = self.allocate_object_id();
                let name = split_object_name(one_component, volume, &source, object_counter);
                object_counter += 1;
                let (new_volume, shift) =
                    split_volume_geometry(volume, component, volume_id, false, false);
                let mut instances = shifted_instances(&source.instances, shift, object_id);
                let mut import_instances = instances.clone();
                let mut result = source.clone();
                result.id = object_id;
                result.name = name;
                result.volumes = vec![new_volume];
                set_split_auto_drop(&mut instances, true);
                set_split_auto_drop(&mut import_instances, true);
                result.instances = instances;
                result.import_instances = import_instances;
                result.cut_identity = None;
                result.config_edits.clear();
                apply_split_metadata(&mut result, &source_metadata, &volume_overrides)?;
                results.push(result);
            }
        }
        if results.len() == 1 {
            return Err(SliceError::InvalidInput(
                "The selected object couldn't be split.".to_owned(),
            ));
        }
        let old_id = source.id;
        self.objects.remove(object);
        self.objects.extend(results.iter().cloned());
        self.replace_model_object_id(old_id, results.iter().map(ProjectObject::id));
        self.replace_project_plate_instances(old_id, &results);
        Ok(results)
    }

    pub(crate) fn split_volume(
        &mut self,
        object: usize,
        volume: usize,
        keep_painting: bool,
    ) -> Result<(), SliceError> {
        let source = self
            .objects
            .get(object)
            .ok_or_else(|| SliceError::InvalidInput(format!("there is no object {object}")))?;
        let source_volume = source.volumes.get(volume).ok_or_else(|| {
            SliceError::InvalidInput(format!("there is no volume {volume} of object {object}"))
        })?;
        if !source_volume.is_splittable() {
            return Err(SliceError::InvalidInput(
                "The target object contains only one part and can not be split.".to_owned(),
            ));
        }
        let mut components: Vec<Component> = split_mesh(&source_volume.mesh)?
            .into_iter()
            .filter(|component| component.mesh.convex_hull_3d().is_some())
            .collect();
        if components.is_empty() {
            return Ok(());
        }
        let source_volume = source_volume.clone();
        let saved_painting = keep_painting
            .then(|| source_volume.save_painting())
            .flatten();
        for component in &mut components {
            restore_painting(
                &mut component.mesh,
                saved_painting.as_ref(),
                component.center,
                None,
            )?;
        }
        // `ModelVolume::split` (`Model.cpp:3018`) sets every part's extruder
        // to the source volume's extruder id.
        let extruder = source_volume.effective_filament(source);
        let volumes = components
            .into_iter()
            .enumerate()
            .map(|(index, component)| {
                let id = self.allocate_volume_ids(1);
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
fn settle_split_result(object: &mut ProjectObject, keep_z: bool) {
    if keep_z {
        for instance in object
            .instances
            .iter_mut()
            .chain(&mut object.import_instances)
        {
            instance.auto_drop = false;
        }
        let min_z = split_result_min_z(&object.volumes, object.instances.first());
        if min_z < 0.0 {
            translate_split_result_z(object, -min_z);
        }
    } else {
        let min_z = split_result_min_z(&object.volumes, object.instances.first());
        if min_z != 0.0 {
            translate_split_result_z(object, -min_z);
        }
    }
}
fn set_split_auto_drop(instances: &mut [ProjectInstance], value: bool) {
    for instance in instances {
        instance.auto_drop = value;
    }
}
fn split_result_min_z(volumes: &[ProjectVolume], instance: Option<&ProjectInstance>) -> f64 {
    let Some(instance) = instance else {
        return 0.0;
    };
    let mut min_z = f64::INFINITY;
    for volume in volumes
        .iter()
        .filter(|volume| volume.volume_type == ProjectVolumeType::ModelPart)
    {
        let matrix = instance.transform.then(volume.transform);
        for vertex in volume.mesh.vertices() {
            min_z = min_z.min(matrix.transform_point(*vertex).z);
        }
    }
    if min_z.is_finite() { min_z } else { 0.0 }
}
fn translate_split_result_z(object: &mut ProjectObject, dz: f64) {
    for instance in object
        .instances
        .iter_mut()
        .chain(&mut object.import_instances)
    {
        instance.transform = instance.transform.pretranslated(Point3d::new(0.0, 0.0, dz));
    }
}
fn object_split_components(
    mesh: &ProjectMesh,
    multi_volume: bool,
) -> Result<Vec<Component>, SliceError> {
    let mut components = split_components(mesh, multi_volume)?;
    // `ModelObject::split` (`Model.cpp:2246`) drops pieces under 3 triangles.
    components.retain(|component| component.mesh.triangles().len() >= 3);
    Ok(components)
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
    let mut volume = ProjectVolume::new(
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
    // The new-mesh constructor copies these; split resets text on the source first.
    volume.precise_seam = source.precise_seam;
    volume.cut_connector = source.cut_connector;
    volume.emboss_shape = source.emboss_shape.clone();
    if keep_config {
        volume.other_options = source.other_options.clone();
    }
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
