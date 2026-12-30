use std::collections::BTreeMap;

use super::super::mass_properties::{MassProperties, mesh_mass_properties};
use super::super::solid_bodies::{MeshInPlace, SolidBody, solid_bodies};
use super::support::{mass_sum, volume_density};
use super::{
    CenterOfMassMarker, CenterOfMassMarkers, MarkerSink, ObjectMarkers, assembly_object,
    assembly_parts, plate_index,
};
use crate::gcode_processor::{MassBox, ObjectMassSum};
use crate::{Point3d, Project, ProjectInstance, ProjectObject, SliceError, Transform3d};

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

#[derive(Default)]
pub struct CenterOfMassCache {
    meshes: BTreeMap<MeshKey, MassProperties>,
    bodies: BTreeMap<u32, CachedBodies>,
}

impl CenterOfMassCache {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn clear(&mut self) {
        self.meshes.clear();
        self.bodies.clear();
    }

    pub fn model_markers(
        &mut self,
        project: &Project,
        filament_densities: &[f64],
        plate_instances: &[Vec<(usize, usize)>],
        dragging: bool,
    ) -> Result<CenterOfMassMarkers, SliceError> {
        let slabs = if dragging { 100 } else { 500 };
        let mut update = CacheUpdate {
            old_meshes: std::mem::take(&mut self.meshes),
            old_bodies: std::mem::take(&mut self.bodies),
            meshes: BTreeMap::new(),
            bodies: BTreeMap::new(),
            slabs,
        };
        let mut sink = MarkerSink {
            plates: BTreeMap::new(),
            markers: CenterOfMassMarkers::default(),
        };
        update.add_project(project, filament_densities, plate_instances, &mut sink)?;
        self.meshes = update.meshes;
        self.bodies = update.bodies;
        sink.markers.plates = sink.plates.into_values().collect();
        Ok(sink.markers)
    }
}

struct CacheUpdate {
    old_meshes: BTreeMap<MeshKey, MassProperties>,
    old_bodies: BTreeMap<u32, CachedBodies>,
    meshes: BTreeMap<MeshKey, MassProperties>,
    bodies: BTreeMap<u32, CachedBodies>,
    slabs: usize,
}

impl CacheUpdate {
    fn add_project(
        &mut self,
        project: &Project,
        densities: &[f64],
        plate_instances: &[Vec<(usize, usize)>],
        sink: &mut MarkerSink,
    ) -> Result<(), SliceError> {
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
            let assembly = assembly_object(object);
            let bodies = if assembly {
                self.assembly_bodies(object, &volumes, densities, self.slabs)?
            } else {
                Vec::new()
            };
            let context = ObjectMarkers {
                object,
                object_index,
                volumes,
                assembly,
                bodies,
                densities,
                plate_instances,
            };
            for (instance_index, instance) in object.instances().iter().enumerate() {
                self.add_instance(&context, instance_index, instance, sink)?;
            }
        }
        Ok(())
    }

    fn add_instance(
        &mut self,
        context: &ObjectMarkers<'_>,
        instance_index: usize,
        instance: &ProjectInstance,
        sink: &mut MarkerSink,
    ) -> Result<(), SliceError> {
        let instance_transform = instance.transform();
        let mut marker = CenterOfMassMarker {
            sum: ObjectMassSum::default(),
            bounds: MassBox::default(),
            assembly: context.assembly,
        };
        for volume in context
            .volumes
            .iter()
            .filter(|volume| volume.volume_type() == crate::ProjectVolumeType::ModelPart)
        {
            let hull_box = self.hull_bounds(volume, instance_transform);
            marker.bounds.merge_box(&hull_box);
        }
        if context.assembly {
            let parts = assembly_parts(&context.bodies, instance_transform, &mut marker);
            if parts.len() > 1 {
                sink.markers.bodies.extend(parts);
            }
        } else {
            self.add_parts(context, instance_transform, &mut marker);
        }
        if marker.sum.mass <= 0.0 {
            return Ok(());
        }
        if let Some(plate) = plate_index(
            context.plate_instances,
            context.object_index,
            instance_index,
        ) {
            let plate_marker = sink
                .plates
                .entry(plate)
                .or_insert_with(|| CenterOfMassMarker {
                    sum: ObjectMassSum::default(),
                    bounds: MassBox::default(),
                    assembly: false,
                });
            plate_marker.sum.add(&marker.sum);
            plate_marker.bounds.merge_box(&marker.bounds);
        }
        sink.markers.objects.push(marker);
        Ok(())
    }

    fn add_parts(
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
            let properties = if let Some(&properties) = self.meshes.get(&key) {
                properties
            } else if let Some(&properties) = self.old_meshes.get(&key) {
                self.meshes.insert(key, properties);
                properties
            } else {
                let properties =
                    mesh_mass_properties(volume.mesh().vertices(), volume.mesh().triangles());
                self.meshes.insert(key, properties);
                properties
            };
            let mut part = properties.transformed(instance_transform.then(volume.transform()));
            part.mass *= volume_density(volume, context.object, context.densities);
            marker.sum.add(&mass_sum(&part));
        }
    }

    fn hull_bounds(
        &self,
        volume: &crate::ProjectVolume,
        instance_transform: Transform3d,
    ) -> MassBox {
        let mut bounds = MassBox::default();
        let Some(hull) = volume.mesh().convex_hull_3d() else {
            return bounds;
        };
        let transform = instance_transform.then(volume.transform());
        for vertex in &hull.vertices {
            let p = transform.transform_point(Point3d::new(
                f64::from(vertex[0]),
                f64::from(vertex[1]),
                f64::from(vertex[2]),
            ));
            bounds.merge_point([p.x, p.y, p.z]);
        }
        bounds
    }

    fn assembly_bodies(
        &mut self,
        object: &ProjectObject,
        volumes: &[&crate::ProjectVolume],
        densities: &[f64],
        slabs: usize,
    ) -> Result<Vec<SolidBody>, SliceError> {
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
        if let Some(cached) = self.old_bodies.get(&object.id())
            && cached.slabs >= slabs
            && cached.volumes == cached_volumes
        {
            self.bodies.insert(object.id(), cached.clone());
            return Ok(cached.bodies.clone());
        }
        let mut vertices = Vec::with_capacity(volumes.len());
        for volume in volumes {
            vertices.push(
                volume
                    .mesh()
                    .vertices()
                    .iter()
                    .map(|point| [point.x as f32, point.y as f32, point.z as f32])
                    .collect::<Vec<_>>(),
            );
        }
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
        let bodies = solid_bodies(&solids, &solid_densities, &negatives, slabs)?;
        self.bodies.insert(
            object.id(),
            CachedBodies {
                volumes: cached_volumes,
                slabs,
                bodies: bodies.clone(),
            },
        );
        Ok(bodies)
    }
}
