use std::collections::BTreeMap;

use super::super::mass_properties::{MassProperties, mesh_mass_properties};
use super::super::solid_bodies::{MeshInPlace, SolidBody, solid_bodies};
use super::support::{mass_sum, volume_density};
use super::{CenterOfMassMarker, CenterOfMassMarkers, MarkerSink, ObjectMarkers, add_instance};
use crate::{Project, ProjectObject, Transform3d};

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
struct MeshKey {
    id: u32,
    geometry: usize,
}

#[derive(Clone, Debug, PartialEq)]
struct CachedVolume {
    id: u32,
    geometry: usize,
    negative: bool,
    density: f64,
    transform: Transform3d,
}

#[derive(Clone, Debug)]
struct CachedBodies {
    volumes: Vec<CachedVolume>,
    slabs: usize,
    bodies: Vec<SolidBody>,
}

/// `m_meshes` for one call: entries are read from the previous call's map
/// and only keys used by this call end up in `next`.
pub(crate) struct MeshCache {
    previous: BTreeMap<MeshKey, MassProperties>,
    next: BTreeMap<MeshKey, MassProperties>,
}

impl MeshCache {
    pub(crate) fn add_parts(
        &mut self,
        context: &ObjectMarkers<'_>,
        instance_transform: Transform3d,
        marker: &mut CenterOfMassMarker,
    ) {
        for volume in context
            .volumes
            .iter()
            .filter(|volume| volume.volume_type() == crate::ProjectVolumeType::ModelPart)
        {
            let key = MeshKey {
                id: volume.id(),
                geometry: volume.mesh().geometry_identity(),
            };
            let properties = if let Some(&properties) = self.next.get(&key) {
                properties
            } else if let Some(&properties) = self.previous.get(&key) {
                self.next.insert(key, properties);
                properties
            } else {
                let properties =
                    mesh_mass_properties(volume.mesh().vertices(), volume.mesh().triangles());
                self.next.insert(key, properties);
                properties
            };
            let mut part = properties.transformed(instance_transform.then(volume.transform()));
            part.mass *= volume_density(volume, context.object, context.densities);
            marker.sum.add(&mass_sum(&part));
        }
    }
}

/// The Prepare markers' `m_meshes` and `m_bodies` caches, kept across drag
/// steps if neither a volume's identity/transform/density/type nor a finer
/// slab count changes (`GLCanvas3D.hpp:502-523`).
#[derive(Default)]
pub struct CenterOfMassCache {
    meshes: BTreeMap<MeshKey, MassProperties>,
    bodies: BTreeMap<u32, CachedBodies>,
}

impl CenterOfMassCache {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn model_markers<F: Fn(usize, usize) -> Option<usize>>(
        &mut self,
        project: &Project,
        filament_densities: &[f64],
        plate_of: F,
        dragging: bool,
    ) -> Result<CenterOfMassMarkers, crate::SliceError> {
        let slabs = if dragging { 100 } else { 500 };
        let mut update = CacheUpdate {
            mesh: MeshCache {
                previous: std::mem::take(&mut self.meshes),
                next: BTreeMap::new(),
            },
            old_bodies: std::mem::take(&mut self.bodies),
            bodies: BTreeMap::new(),
            slabs,
        };
        let mut sink = MarkerSink {
            plates: BTreeMap::new(),
            markers: CenterOfMassMarkers::default(),
        };
        update.add_project(project, filament_densities, &plate_of, &mut sink)?;
        self.meshes = update.mesh.next;
        self.bodies = update.bodies;
        sink.markers.plates = sink.plates.into_values().collect();
        Ok(sink.markers)
    }
}

struct CacheUpdate {
    mesh: MeshCache,
    old_bodies: BTreeMap<u32, CachedBodies>,
    bodies: BTreeMap<u32, CachedBodies>,
    slabs: usize,
}

impl CacheUpdate {
    fn add_project<F: Fn(usize, usize) -> Option<usize>>(
        &mut self,
        project: &Project,
        densities: &[f64],
        plate_of: &F,
        sink: &mut MarkerSink,
    ) -> Result<(), crate::SliceError> {
        for (object_index, object) in project.objects().iter().enumerate() {
            let volumes: Vec<_> = object
                .volumes()
                .iter()
                .filter(|volume| {
                    matches!(
                        volume.volume_type(),
                        crate::ProjectVolumeType::ModelPart
                            | crate::ProjectVolumeType::NegativeVolume
                    )
                })
                .collect();
            if volumes.is_empty() || object.instances().is_empty() {
                continue;
            }
            let assembly = super::assembly_object(object);
            if assembly {
                self.update_bodies(object, &volumes, densities)?;
            }
            let bodies = if assembly {
                self.bodies
                    .get(&object.id())
                    .map(|cached| cached.bodies.as_slice())
            } else {
                None
            };
            let context = ObjectMarkers {
                object,
                object_index,
                volumes,
                assembly,
                bodies,
                densities,
            };
            for (instance_index, instance) in object.instances().iter().enumerate() {
                add_instance(
                    &mut self.mesh,
                    &context,
                    (instance_index, instance),
                    plate_of,
                    sink,
                )?;
            }
        }
        Ok(())
    }

    fn update_bodies(
        &mut self,
        object: &ProjectObject,
        volumes: &[&crate::ProjectVolume],
        densities: &[f64],
    ) -> Result<(), crate::SliceError> {
        let cached_volumes: Vec<CachedVolume> = volumes
            .iter()
            .map(|volume| {
                let negative = volume.volume_type() == crate::ProjectVolumeType::NegativeVolume;
                CachedVolume {
                    id: volume.id(),
                    geometry: volume.mesh().geometry_identity(),
                    negative,
                    density: if negative {
                        0.0
                    } else {
                        volume_density(volume, object, densities)
                    },
                    transform: volume.transform(),
                }
            })
            .collect();
        if let Some(cached) = self.old_bodies.remove(&object.id())
            && cached.slabs >= self.slabs
            && cached.volumes == cached_volumes
        {
            self.bodies.insert(object.id(), cached);
            return Ok(());
        }
        let bodies = compute_bodies(object, volumes, densities, self.slabs)?;
        self.bodies.insert(
            object.id(),
            CachedBodies {
                volumes: cached_volumes,
                slabs: self.slabs,
                bodies,
            },
        );
        Ok(())
    }
}

fn compute_bodies(
    object: &ProjectObject,
    volumes: &[&crate::ProjectVolume],
    densities: &[f64],
    slabs: usize,
) -> Result<Vec<SolidBody>, crate::SliceError> {
    let vertices: Vec<Vec<[f32; 3]>> = volumes
        .iter()
        .map(|volume| {
            volume
                .mesh()
                .vertices()
                .iter()
                .map(|point| [point.x as f32, point.y as f32, point.z as f32])
                .collect()
        })
        .collect();
    let mut solids = Vec::new();
    let mut solid_densities = Vec::new();
    let mut negatives = Vec::new();
    for (index, volume) in volumes.iter().enumerate() {
        let mesh = MeshInPlace {
            vertices: &vertices[index],
            triangles: volume.mesh().triangles(),
            transform: volume.transform(),
        };
        if volume.volume_type() == crate::ProjectVolumeType::NegativeVolume {
            negatives.push(mesh);
        } else {
            solids.push(mesh);
            solid_densities.push(volume_density(volume, object, densities));
        }
    }
    solid_bodies(&solids, &solid_densities, &negatives, slabs)
}
