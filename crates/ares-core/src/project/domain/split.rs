//! Native `ModelObject::split` and `ModelVolume::split` model mutations.

use super::{
    Point3d, Project, ProjectInstance, ProjectMesh, ProjectObject, ProjectVolume,
    ProjectVolumeType, Transform3d,
};
use crate::{SliceError, mesh_slicer::index_mesh_edges, options::OrcaInt};

#[derive(Clone)]
struct Component {
    mesh: ProjectMesh,
    center: Point3d,
}

impl Project {
    pub(crate) fn split_object(&mut self, object: usize) -> Result<Vec<ProjectObject>, SliceError> {
        let source = self
            .objects
            .get(object)
            .ok_or_else(|| SliceError::InvalidInput(format!("there is no object {object}")))?;
        if source.instances.len() != 1 {
            return Err(SliceError::InvalidInput(
                "split requires an object with one instance".to_owned(),
            ));
        }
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
        let multi_volume = source.volumes.len() > 1;
        let mut next_object_id = self.next_object_id();
        let mut next_volume_id = self.next_volume_id();
        let mut results = Vec::new();
        let mut object_counter = 1;

        for volume in model_parts {
            let components = if multi_volume {
                let faces = (0..volume.mesh.triangles().len()).collect::<Vec<_>>();
                vec![component(&volume.mesh, &faces)]
            } else {
                split_mesh(&volume.mesh)?
            };
            if components.is_empty() {
                continue;
            }
            let one_component = components.len() == 1;
            for component in components {
                let volume_id = next_volume_id;
                next_volume_id += 1;
                let object_id = next_object_id;
                next_object_id += 1;
                let name = split_object_name(one_component, volume, source, object_counter);
                object_counter += 1;
                let (new_volume, shift) =
                    split_volume_geometry(volume, component, volume_id, false);
                let instances = shifted_instances(&source.instances, shift, object_id);
                let import_instances = instances.clone();
                let mut result = source.clone();
                result.id = object_id;
                result.name = name;
                result.volumes = vec![new_volume];
                result.instances = instances;
                result.import_instances = import_instances;
                result.cut_identity = None;
                results.push(result);
            }
        }
        if results.len() < 2 {
            return Err(SliceError::InvalidInput(
                "the object does not contain multiple splittable components".to_owned(),
            ));
        }
        let old_id = source.id;
        self.objects
            .splice(object..=object, results.iter().cloned());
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
                let (mut volume, _) = split_volume_geometry(&source_volume, component, id, true);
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
                model
                    .object_ids
                    .splice(index..=index, new_ids.iter().copied());
            }
        }
    }

    fn replace_project_plate_instances(&mut self, old_id: u32, results: &[ProjectObject]) {
        let identities = results
            .iter()
            .flat_map(|object| {
                object.instances.iter().map(|instance| {
                    [
                        instance.object_id,
                        instance.instance_id,
                        instance.labeled_id(),
                    ]
                })
            })
            .collect::<Vec<_>>();
        for index in 0..self.plates.len() {
            let mut instances = self.plates[index].instances().to_vec();
            if let Some(position) = instances.iter().position(|identity| identity[0] == old_id) {
                instances.splice(position..=position, identities.iter().copied());
                self.replace_plate_instances(index, instances);
            }
        }
    }
}

fn split_mesh(mesh: &ProjectMesh) -> Result<Vec<Component>, SliceError> {
    if mesh.triangles().len() < 3 {
        return Ok(Vec::new());
    }
    let topology = index_mesh_edges(mesh.triangles())?;
    let neighbors = topology.build_face_neighbors();
    let mut visited = vec![false; mesh.triangles().len()];
    let mut components = Vec::new();
    // `NeighborVisitor::visit` (`MeshSplitImpl.hpp:55-82`): a stack, so faces are
    // recorded in DFS discovery order, neighbors in local-edge order.
    for first in 0..visited.len() {
        if visited[first] {
            continue;
        }
        let faces = collect_component_faces(first, &neighbors, &mut visited);
        if faces.len() < 3 {
            continue;
        }
        components.push(component(mesh, &faces));
    }
    Ok(components)
}

fn collect_component_faces(
    first: usize,
    neighbors: &[[Option<usize>; 3]],
    visited: &mut [bool],
) -> Vec<usize> {
    let mut faces = vec![first];
    visited[first] = true;
    let mut stack = vec![first];
    while let Some(face) = stack.pop() {
        for neighbor in neighbors[face].into_iter().flatten() {
            if std::mem::replace(&mut visited[neighbor], true) {
                continue;
            }
            faces.push(neighbor);
            stack.push(neighbor);
        }
    }
    faces
}

fn component(mesh: &ProjectMesh, faces: &[usize]) -> Component {
    let mut vertices = Vec::new();
    let mut remap = std::collections::BTreeMap::new();
    let mut triangles = Vec::with_capacity(faces.len());
    let mut face_properties = Vec::with_capacity(faces.len());
    for &face in faces {
        let triangle = mesh.triangles()[face].map(|index| {
            *remap.entry(index).or_insert_with(|| {
                let mapped = vertices.len() as u32;
                vertices.push(mesh.vertices()[index as usize]);
                mapped
            })
        });
        triangles.push(triangle);
        if let Some(property) = mesh.face_properties().get(face) {
            face_properties.push(property.clone());
        }
    }
    let mut min = [f64::INFINITY; 3];
    let mut max = [f64::NEG_INFINITY; 3];
    for vertex in &vertices {
        for axis in 0..3 {
            min[axis] = min[axis].min([vertex.x, vertex.y, vertex.z][axis]);
            max[axis] = max[axis].max([vertex.x, vertex.y, vertex.z][axis]);
        }
    }
    let center = Point3d::new(
        (min[0] + max[0]) * 0.5,
        (min[1] + max[1]) * 0.5,
        (min[2] + max[2]) * 0.5,
    );
    for vertex in &mut vertices {
        vertex.x -= center.x;
        vertex.y -= center.y;
        vertex.z -= center.z;
    }
    // `TriangleMesh::split` (`TriangleMesh.cpp:406-421`) flips a part whose signed
    // volume is negative.
    let signed_volume: f64 = triangles
        .iter()
        .map(|&[a, b, c]| {
            let p = |i: u32| vertices[i as usize];
            let (p0, p1, p2) = (p(a), p(b), p(c));
            (p0.x * (p1.y * p2.z - p1.z * p2.y) - p0.y * (p1.x * p2.z - p1.z * p2.x)
                + p0.z * (p1.x * p2.y - p1.y * p2.x))
                / 6.0
        })
        .sum();
    if signed_volume < 0.0 {
        for triangle in &mut triangles {
            triangle.swap(1, 2);
        }
    }
    Component {
        mesh: ProjectMesh::new(vertices, triangles, face_properties),
        center,
    }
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
    let volume = ProjectVolume::new(
        String::new(),
        id,
        component.mesh,
        transform,
        (
            source.name.clone(),
            source.volume_type,
            source.region_overrides.clone(),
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
