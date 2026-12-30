//! `GLCanvas3D::CenterOfMass::model_markers` (`GLCanvas3D.cpp:1014-1020,
//! 1041-1158`) and its `m_meshes` / `m_bodies` caches.

use std::collections::BTreeMap;

mod support;

use self::support::{mass_sum, plate_index, volume_density};
use super::mass_properties::{MassProperties, mesh_mass_properties};
use super::solid_bodies::{MeshInPlace, SolidBody, solid_bodies};
use crate::gcode_processor::{MassBox, ObjectMassSum};
use crate::{OrcaFloat, Point3d, Project, ProjectInstance, ProjectObject, SliceError, Transform3d};

pub(super) const DEFAULT_FILAMENT_DENSITY: f64 = 1.245_f32 as f64;

#[derive(Clone, Debug, PartialEq)]
pub struct CenterOfMassMarker {
    pub sum: ObjectMassSum,
    pub bounds: MassBox,
    pub assembly: bool,
}

impl CenterOfMassMarker {
    pub fn center(&self) -> [f64; 3] {
        std::array::from_fn(|axis| self.sum.moment[axis] / self.sum.mass)
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct CenterOfMassMarkers {
    pub plates: Vec<CenterOfMassMarker>,
    pub objects: Vec<CenterOfMassMarker>,
    pub supports: Vec<CenterOfMassMarker>,
    pub bodies: Vec<CenterOfMassMarker>,
}

#[derive(Clone, Debug, PartialEq)]
struct CachedVolume {
    id: u32,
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

struct MarkerSink {
    plates: BTreeMap<usize, CenterOfMassMarker>,
    markers: CenterOfMassMarkers,
}

struct ObjectMarkers<'a> {
    project: &'a Project,
    object: &'a ProjectObject,
    volumes: Vec<&'a crate::ProjectVolume>,
    assembly: bool,
    bodies: Vec<SolidBody>,
    densities: &'a [OrcaFloat],
}

fn assembly_object(object: &ProjectObject) -> bool {
    object
        .volumes()
        .iter()
        .filter(|volume| volume.volume_type() == crate::ProjectVolumeType::ModelPart)
        .count()
        > 1
        || object
            .volumes()
            .iter()
            .any(|volume| volume.volume_type() == crate::ProjectVolumeType::NegativeVolume)
}

/// The Prepare markers' `m_meshes` and `m_bodies` caches, kept across drag
/// steps if neither a volume's transform/density/type nor a finer slab count
/// changes (`GLCanvas3D.hpp:502-523`).
#[derive(Default)]
pub struct CenterOfMassCache {
    meshes: BTreeMap<u32, MassProperties>,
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
        dragging: bool,
    ) -> Result<CenterOfMassMarkers, SliceError> {
        let slabs = if dragging { 100 } else { 500 };
        let densities = &project.settings().filament.gcode.filament_density.0;
        let mut sink = MarkerSink {
            plates: BTreeMap::new(),
            markers: CenterOfMassMarkers::default(),
        };
        self.add_project(project, densities, slabs, &mut sink)?;
        sink.markers.plates = sink.plates.into_values().collect();
        Ok(sink.markers)
    }

    fn add_project(
        &mut self,
        project: &Project,
        densities: &[OrcaFloat],
        slabs: usize,
        sink: &mut MarkerSink,
    ) -> Result<(), SliceError> {
        for object in project.objects() {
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
                self.assembly_bodies(object, &volumes, densities, slabs)?
            } else {
                Vec::new()
            };
            let context = ObjectMarkers {
                project,
                object,
                volumes,
                assembly,
                bodies,
                densities,
            };
            for instance in object.instances() {
                self.add_instance(&context, instance, sink)?;
            }
        }
        Ok(())
    }

    fn add_instance(
        &mut self,
        context: &ObjectMarkers<'_>,
        instance: &ProjectInstance,
        sink: &mut MarkerSink,
    ) -> Result<(), SliceError> {
        if !instance.is_printable() {
            return Ok(());
        }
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
        if let Some(plate) = plate_index(context.project, context.object, instance) {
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
            let properties = *self.meshes.entry(volume.id()).or_insert_with(|| {
                mesh_mass_properties(volume.mesh().vertices(), volume.mesh().triangles())
            });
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
        densities: &[OrcaFloat],
        slabs: usize,
    ) -> Result<Vec<SolidBody>, SliceError> {
        let cached_volumes: Vec<CachedVolume> = volumes
            .iter()
            .map(|volume| {
                let negative = volume.volume_type() == crate::ProjectVolumeType::NegativeVolume;
                CachedVolume {
                    id: volume.id(),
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
        if let Some(cached) = self.bodies.get(&object.id())
            && cached.slabs >= slabs
            && cached.volumes == cached_volumes
        {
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

fn assembly_parts(
    bodies: &[SolidBody],
    transform: Transform3d,
    marker: &mut CenterOfMassMarker,
) -> Vec<CenterOfMassMarker> {
    let mut parts = Vec::new();
    for body in bodies {
        if body.mass <= 0.0 {
            continue;
        }
        let part = CenterOfMassMarker {
            sum: mass_sum(&body.transformed(transform)),
            bounds: body.bounding_box(transform),
            assembly: false,
        };
        marker.sum.add(&part.sum);
        parts.push(part);
    }
    parts
}

/// The Prepare marker state (`GLCanvas3D::CenterOfMass`): the caches and
/// `model_markers`.
#[derive(Default)]
pub struct CenterOfMass {
    cache: CenterOfMassCache,
}

impl CenterOfMass {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn clear(&mut self) {
        self.cache.clear();
    }

    pub fn model_markers(
        &mut self,
        project: &Project,
        dragging: bool,
    ) -> Result<CenterOfMassMarkers, SliceError> {
        self.cache.model_markers(project, dragging)
    }
}
